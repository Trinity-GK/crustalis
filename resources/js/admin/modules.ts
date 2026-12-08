// Sidebar entries from installed modules. A module adds them in
// `modules/<name>/resources/js/admin/nav.ts`, which default-exports a `ModuleNav`.
import type { NavigationMenuItem } from '@nuxt/ui';
import type { SharedProps } from '@/shared/types';

export interface ModuleNavEntry {
    label: string;
    /** A Nuxt UI icon name, such as `i-lucide-flask-conical`. */
    icon: string;
    to: string;
}

/** Given the translator and the shared props, the entries to show (permissions are checked again on the server). */
export type ModuleNav = (context: { t: (text: string) => string; props: SharedProps }) => ModuleNavEntry[];

export function moduleEntries(
    navs: ModuleNav[],
    context: Parameters<ModuleNav>[0],
    isActive: (to: string) => boolean,
): NavigationMenuItem[] {
    return navs.flatMap((nav) => nav(context)).map((entry) => ({ ...entry, active: isActive(entry.to) }));
}
