/**
 * Data shapes come from the Rust structs the server sends (`resources/js/shared/generated`,
 * regenerated with `npm run types:generate`), so a renamed or removed field on the server fails
 * `npm run types:check` here instead of failing in the browser.
 */
import type { PersonalAccessToken, SharedProps } from './generated';

export type * from './generated';

export type RoleKey = string;

/** A personal API token as listed on the API tokens page. */
export type ApiToken = PersonalAccessToken;

// Pagination comes from the framework, which ts-rs can't see...
export interface PaginationLink {
    url: string | null;
    label: string;
    page: number | null;
    active: boolean;
}

export interface Paginated<T> {
    data: T[];
    links: PaginationLink[];
    current_page: number;
    last_page: number;
    total: number;
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        flashDataType: {
            toast?: string;
        };
        sharedPageProps: SharedProps;
        // Props pages give the admin's persistent layouts (see resources/js/admin/components/PageMeta.vue).
        namedLayoutProps: {
            app: { title?: string };
            account: { title?: string; description?: string };
            auth: { title?: string; description?: string };
        };
    }
}
