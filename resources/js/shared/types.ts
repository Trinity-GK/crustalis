export type Role = 'user' | 'editor' | 'admin';

export type PageStatus = 'draft' | 'published';

export interface User {
    id: number;
    name: string;
    email: string;
    email_verified_at: string | null;
    role: Role;
    suspended_at: string | null;
    two_factor_confirmed_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface CmsPage {
    id: number;
    author_id: number | null;
    title: string;
    slug: string;
    excerpt: string | null;
    body: string;
    status: PageStatus;
    published_at: string | null;
    created_at: string;
    updated_at: string;
}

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
        sharedPageProps: {
            appName: string;
            status: string | null;
            canRegister: boolean;
            links: { site: string; admin: string };
            auth: {
                user: User | null;
                can: { managePages: boolean; manageUsers: boolean };
            };
        };
    }
}
