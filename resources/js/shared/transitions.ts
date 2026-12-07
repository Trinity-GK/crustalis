import type { VisitOptions } from '@inertiajs/core';

/**
 * Page transitions, like Nuxt's pageTransition: moving to another page cross-fades the page content
 * (the element styled with `view-transition-name: page`) using the browser's View Transitions API.
 * Form submissions and in-place updates (filters, live validation) don't animate, and nothing
 * animates for people who prefer reduced motion (see the CSS next to `view-transition-name`).
 */
export function withPageTransitions(_href: string, options: VisitOptions): VisitOptions {
    const navigation = (options.method ?? 'get') === 'get' && !options.preserveState;

    return { ...options, viewTransition: options.viewTransition ?? navigation };
}
