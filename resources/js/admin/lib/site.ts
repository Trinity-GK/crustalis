import { usePage } from '@inertiajs/vue3';

/** Absolute links to the public site, which runs as its own service (SITE_URL). */
export function useSiteUrl(): (path: string) => string {
    const page = usePage();

    return (path: string) => `${page.props.links.site}${path}`;
}
