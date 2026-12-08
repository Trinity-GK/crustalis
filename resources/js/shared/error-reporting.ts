/**
 * Browser error reporting in Sentry's protocol, configured at runtime from the shared
 * `errorReporting` prop (null unless SENTRY_DSN and SENTRY_FRONTEND_SAMPLE_RATE are set; see
 * src/support/error_reporting.rs). Hand-written rather than @sentry/browser to keep both bundles
 * small and to send only what's listed here: the error's type, a scrubbed message, a stack trace
 * without query strings, the page's path (no query or hash), the bundle, browser and release.
 * No user, cookies, breadcrumbs, form contents or session replays.
 */
import type { BrowserReporting } from '@/shared/generated/BrowserReporting';

/** The most reports one page load sends, so an error in a loop can't flood the tracker. */
const MAX_REPORTS = 5;

const SECRET_KEYS =
    /(password|passwd|secret|token|api_?key|authorization|cookie|session)(["']?\s*[:=]\s*["']?)[^\s"'&,;]+/gi;

/** Removes emails, credentials in URLs, `key=value` secrets, bearer tokens and long token-like strings. */
export function scrub(text: string): string {
    return text
        .replace(/\b([a-z][a-z0-9+.-]*:\/\/)[^\s/@]+@/gi, '$1[redacted]@')
        .replace(/[^\s@"'<>()]+@[^\s@"'<>()]+\.[a-z]{2,}/gi, '[email]')
        .replace(SECRET_KEYS, '$1$2[redacted]')
        .replace(/\b(bearer|basic)\s+[^\s"']+/gi, '$1 [redacted]')
        .replace(/(?=[A-Za-z0-9_+/=.-]*\d)(?=[A-Za-z0-9_+/=.-]*[A-Za-z])[A-Za-z0-9_+/=.-]{24,}/g, '[redacted]');
}

/** Drops query strings and fragments from the URLs in a stack trace. */
function cleanStack(stack: string | undefined): string | undefined {
    return stack ? scrub(stack.replace(/\?[^\s:)]*/g, '').slice(0, 4000)) : undefined;
}

function eventId(): string {
    const bytes = crypto.getRandomValues(new Uint8Array(16));
    return Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
}

let report: ((error: unknown) => void) | undefined;

/** Reports an error caught elsewhere (like Vue's error handler); does nothing when reporting is off. */
export function reportError(error: unknown): void {
    report?.(error);
}

/** Starts reporting for this page load. `bundle` is `site` or `admin`. */
export function startErrorReporting(bundle: 'site' | 'admin'): void {
    if (typeof window === 'undefined') return;

    const config = initialProps()?.errorReporting as BrowserReporting | null | undefined;
    if (!config) return;

    let sent = 0;

    report = (error: unknown) => {
        if (sent >= MAX_REPORTS || Math.random() >= config.sampleRate) return;
        sent += 1;

        const type = error instanceof Error ? error.name : 'Error';
        const message = error instanceof Error ? error.message : String(error);
        const stack = error instanceof Error ? cleanStack(error.stack) : undefined;
        const id = eventId();

        const event = {
            event_id: id,
            timestamp: Date.now() / 1000,
            platform: 'javascript',
            level: 'error',
            environment: config.environment,
            release: config.release,
            tags: { service: bundle },
            request: { url: location.origin + location.pathname },
            exception: { values: [{ type, value: scrub(message).slice(0, 1000) }] },
            extra: { stack },
        };
        const body = `${JSON.stringify({ event_id: id })}\n${JSON.stringify({ type: 'event' })}\n${JSON.stringify(event)}\n`;

        // text/plain keeps it a simple request (no preflight); keepalive lets it outlive navigation.
        void fetch(config.endpoint, {
            method: 'POST',
            body,
            keepalive: true,
            credentials: 'omit',
            referrerPolicy: 'no-referrer',
            headers: { 'content-type': 'text/plain;charset=UTF-8' },
        }).catch(() => {});
    };

    // Failed image or script loads fire `error` too, with neither an error nor a message.
    window.addEventListener('error', (event) => {
        if (event.error || event.message) reportError(event.error ?? event.message);
    });
    window.addEventListener('unhandledrejection', (event) => reportError(event.reason));
}

function initialProps(): Record<string, unknown> | undefined {
    const element = document.querySelector('script[data-page][type="application/json"]');
    if (!element?.textContent) return undefined;

    try {
        return JSON.parse(element.textContent).props;
    } catch {
        return undefined;
    }
}
