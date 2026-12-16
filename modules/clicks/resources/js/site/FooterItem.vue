<script lang="ts">
// The site layout mounts this anew on every Inertia visit, so what's waiting to be sent and the
// page last counted live here, once per page load, rather than in each instance.
type Reported = { kind: 'view' | 'click'; path: string; element?: string; label?: string; target?: string; at: number };

let queue: Reported[] = [];
let shown = '';
</script>

<script setup lang="ts">
// Reports the pages a visitor opens and what they click (modules/clicks/src/site.rs), while the
// module records. Nothing is stored in the browser: no cookie, no storage, no id of our own. What's
// sent is the page's path, what was clicked as tag names and ids (`nav › a#home`), a link's or
// button's words and where a link goes; never what anyone typed. Signed-in people aren't reported,
// and neither is anyone whose browser asks not to be tracked. Renders nothing itself.
import { router, usePage } from '@inertiajs/vue3';
import { onBeforeUnmount, onMounted } from 'vue';
import { route } from '@/shared/routes';

const page = usePage();

const CLICKABLE =
    'a[href],button,summary,label,select,[role="button"],[role="link"],[role="tab"],[role="menuitem"],[data-goal],' +
    'input[type="submit"],input[type="button"],input[type="checkbox"],input[type="radio"]';
const AREAS = 'header,nav,main,aside,footer,form,dialog';
const MOST = 20;

let timer: ReturnType<typeof setInterval> | undefined;

function wanted(): boolean {
    const optedOut = (navigator as Navigator & { globalPrivacyControl?: boolean }).globalPrivacyControl === true;
    return Boolean(page.props.modules.clicks) && !page.props.auth?.user && !optedOut && navigator.doNotTrack !== '1';
}

function flush(): void {
    if (queue.length === 0) {
        return;
    }
    const now = Date.now();
    const events = queue.map(({ at, ...event }) => ({ ...event, ago: Math.max(0, now - at) }));
    queue = [];
    const blob = new Blob([JSON.stringify({ events })], { type: 'application/json' });
    const url = route('clicks.site.store');
    if (!navigator.sendBeacon?.(url, blob)) {
        void fetch(url, { method: 'POST', body: blob, keepalive: true }).catch(() => undefined);
    }
}

function push(event: Omit<Reported, 'at' | 'path'>, path = location.pathname): void {
    queue.push({ ...event, path, at: Date.now() });
    if (queue.length >= MOST) {
        flush();
    }
}

function describe(element: Element): string {
    const tag = element.tagName.toLowerCase();
    const type = tag === 'input' ? `[type=${(element as HTMLInputElement).type}]` : '';
    const id = element.id && /^[A-Za-z][\w-]{0,40}$/.test(element.id) ? `#${element.id}` : '';
    const area = element.parentElement?.closest(AREAS)?.tagName.toLowerCase();

    return [area, `${tag}${type}${id}`].filter(Boolean).join(' › ');
}

function words(element: Element): string | undefined {
    const named =
        element.getAttribute('data-goal') ?? element.getAttribute('aria-label') ?? element.getAttribute('title');
    if (named?.trim()) {
        return named.trim();
    }
    if (element instanceof HTMLInputElement) {
        return ['submit', 'button'].includes(element.type) ? element.value : undefined;
    }
    if (element instanceof HTMLSelectElement) {
        return undefined;
    }

    return (element as HTMLElement).innerText?.replace(/\s+/g, ' ').trim().slice(0, 80) || undefined;
}

function where(element: Element): string | undefined {
    if (!(element instanceof HTMLAnchorElement)) {
        return undefined;
    }
    try {
        const url = new URL(element.href, location.href);
        return url.origin === location.origin ? url.pathname : `${url.protocol}//${url.host}`;
    } catch {
        return undefined;
    }
}

function clicked(event: MouseEvent): void {
    const target = event.target instanceof Element ? event.target : null;
    if (!target || !wanted()) {
        return;
    }
    const clickable = target.closest(CLICKABLE);
    const element = clickable ?? target;
    push({
        kind: 'click',
        element: describe(element),
        label: clickable ? words(clickable) : undefined,
        target: clickable ? where(clickable) : undefined,
    });
}

// Inertia may announce the page this script loaded on as a visit too: a page counts once until
// the visitor moves to another.
function viewed(url: string): void {
    const path = new URL(url, location.href).pathname;
    if (path !== shown && wanted()) {
        shown = path;
        push({ kind: 'view' }, path);
    }
}

function hidden(): void {
    if (document.visibilityState === 'hidden') {
        flush();
    }
}

let stopNavigate: VoidFunction | undefined;

onMounted(() => {
    viewed(location.href);
    stopNavigate = router.on('navigate', (event) => viewed(event.detail.page.url));
    document.addEventListener('click', clicked, { capture: true, passive: true });
    document.addEventListener('visibilitychange', hidden);
    window.addEventListener('pagehide', flush);
    timer = setInterval(flush, 5000);
});

onBeforeUnmount(() => {
    flush();
    stopNavigate?.();
    document.removeEventListener('click', clicked, { capture: true });
    document.removeEventListener('visibilitychange', hidden);
    window.removeEventListener('pagehide', flush);
    clearInterval(timer);
});
</script>

<template>
    <span hidden />
</template>
