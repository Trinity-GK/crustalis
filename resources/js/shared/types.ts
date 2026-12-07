export type RoleKey = string;

export type PageStatus = 'draft' | 'published';

export interface User {
    id: number;
    name: string;
    email: string;
    email_verified_at: string | null;
    role: RoleKey;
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
    deleted_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface PageRevision {
    id: number;
    page_id: number;
    user_id: number | null;
    title: string;
    slug: string;
    status: PageStatus;
    created_at: string;
}

export interface PageTranslation {
    id: number;
    page_id: number;
    locale: string;
    title: string;
    slug: string;
    excerpt: string | null;
    body: string;
    updated_at: string;
}

/** A page as a reader sees it in one language, with that language's URL. */
export type LocalizedPage = CmsPage & { locale: string; url: string };

export interface PageAlternate {
    locale: string;
    url: string;
}

export interface Role {
    id: number;
    key: string;
    name: string;
    description: string | null;
    is_system: boolean;
}

export interface RoleOption {
    label: string;
    value: string;
}

export interface MediaItem {
    id: number;
    original_name: string;
    mime: string;
    size: number;
    width: number;
    height: number;
    alt: string | null;
    created_at: string;
    urls: { original: string; large: string; thumb: string };
}

export interface AuditEntry {
    id: number;
    actor_id: number | null;
    actorName: string | null;
    event: string;
    description: string;
    subject_type: string | null;
    subject_id: number | null;
    properties: Record<string, unknown> | null;
    ip_address: string | null;
    user_agent: string | null;
    created_at: string;
}

export interface BrowserSession {
    id: string;
    device: string;
    ipAddress: string | null;
    lastActive: string;
    isCurrent: boolean;
}

export interface ApiToken {
    id: number;
    name: string;
    prefix: string;
    abilities: string;
    last_used_at: string | null;
    expires_at: string | null;
    created_at: string;
}

export interface Honeypot {
    field: string;
    token: string;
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

export interface Can {
    accessAdmin: boolean;
    managePages: boolean;
    manageMedia: boolean;
    manageUsers: boolean;
    manageRoles: boolean;
    manageSettings: boolean;
    viewAudit: boolean;
    manageSystem: boolean;
}

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        flashDataType: {
            toast?: string;
        };
        sharedPageProps: {
            appName: string;
            site: { tagline: string; footerText: string; contactEmail: string };
            status: string | null;
            canRegister: boolean;
            impersonatedBy: string | null;
            locale: string;
            locales: string[];
            messages: Record<string, string>;
            links: { site: string; admin: string };
            auth: {
                user: User | null;
                permissions: string[];
                can: Can;
            };
        };
    }
}
