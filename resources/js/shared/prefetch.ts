import { router } from '@inertiajs/vue3';
import { routes } from '@/shared/routes';

/**
 * Prefetches a page when the pointer rests on a link to it, like NuxtLink does, so the click feels
 * instant. Works for every link inside the app (Nuxt UI buttons, menus, tables), not only Inertia's
 * <Link prefetch>.
 *
 * Only GET routes that render a page are prefetched, matched against the generated route table,
 * so hovering never starts a download, a sign-out, or anything else with a side effect.
 */

// Handlers that answer GET but aren't plain pages, or whose request itself does something.
const NEVER = [/download/, /^health\./, /^seo\./, /^api\./, /^impersonations\./, /^locales\./];

const pages = Object.entries(routes)
    .filter(
        ([name, route]) =>
            (route.methods as readonly string[]).includes('GET') && !NEVER.some((rule) => rule.test(name)),
    )
    .map(([, route]) => new RegExp(`^${route.uri.replace(/\{\w+\}/g, '[^/]+').replace(/\/$/, '')}/?$`));

const HOVER_DELAY_MS = 75;

function prefetchable(link: HTMLAnchorElement): string | null {
    if (link.target === '_blank' || link.hasAttribute('download')) return null;

    const url = new URL(link.href, window.location.href);
    if (url.origin !== window.location.origin || url.pathname === window.location.pathname) return null;

    return pages.some((page) => page.test(url.pathname)) ? url.pathname + url.search : null;
}

/** Starts prefetching on hover for links inside `root` (call once, from a layout). */
export function prefetchOnHover(root: HTMLElement): () => void {
    let timer: ReturnType<typeof setTimeout> | undefined;

    function onOver(event: MouseEvent): void {
        const link = (event.target as Element | null)?.closest?.('a[href]');
        if (!(link instanceof HTMLAnchorElement)) return;

        const href = prefetchable(link);
        if (!href) return;

        clearTimeout(timer);
        timer = setTimeout(() => router.prefetch(href, { method: 'get' }, { cacheFor: '30s' }), HOVER_DELAY_MS);
    }

    function onOut(): void {
        clearTimeout(timer);
    }

    root.addEventListener('mouseover', onOver);
    root.addEventListener('mouseout', onOut);

    return () => {
        root.removeEventListener('mouseover', onOver);
        root.removeEventListener('mouseout', onOut);
        clearTimeout(timer);
    };
}
