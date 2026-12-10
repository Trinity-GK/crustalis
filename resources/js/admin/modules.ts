// Sidebar entries from installed modules. A module adds them in
// `modules/<name>/resources/js/admin/nav.ts`, which default-exports a `ModuleNav`.
import type { NavigationMenuItem } from '@nuxt/ui';
import type { SharedProps } from '@/shared/types';

/** The core's sidebar groups a module can file an entry under, instead of adding a main entry. */
export type NavSection = 'settings' | 'system';

export interface ModuleNavLink {
    label: string;
    to: string;
    /** A Nuxt UI icon name, such as `i-lucide-flask-conical`. */
    icon?: string;
}

export interface ModuleNavEntry extends ModuleNavLink {
    icon: string;
    /**
     * Screens shown as a submenu under this entry, which then only opens and closes it: list the
     * entry's own screen here too, usually first.
     */
    children?: ModuleNavLink[];
    /** Shown in this core group's submenu instead of as a main entry. */
    under?: NavSection;
}

/** Given the translator and the shared props, the entries to show (permissions are checked again on the server). */
export type ModuleNav = (context: { t: (text: string) => string; props: SharedProps }) => ModuleNavEntry[];

/** The link the current page belongs to: the longest `to` the URL starts with. */
export function activeLink(url: string, links: string[]): string | undefined {
    const path = url.split('?')[0];
    return links
        .filter((to) => (to === '/admin' ? path === to : path === to || path.startsWith(`${to}/`)))
        .sort((a, b) => b.length - a.length)[0];
}

/** A sidebar item, with its submenu open while one of its screens is shown. */
export function navItem(entry: ModuleNavEntry, url: string): NavigationMenuItem {
    const children = entry.children ?? [];
    if (children.length === 0) {
        return { label: entry.label, icon: entry.icon, to: entry.to, active: activeLink(url, [entry.to]) === entry.to };
    }

    const current = activeLink(
        url,
        children.map((child) => child.to),
    );

    return {
        label: entry.label,
        icon: entry.icon,
        defaultOpen: current !== undefined,
        active: current !== undefined,
        children: children.map((child) => ({
            label: child.label,
            icon: child.icon,
            to: child.to,
            active: child.to === current,
        })),
    };
}

/** The modules' entries, split into main entries and those filed under a core group. */
export function moduleEntries(
    navs: ModuleNav[],
    context: Parameters<ModuleNav>[0],
): { main: ModuleNavEntry[]; under: Record<NavSection, ModuleNavLink[]> } {
    const entries = navs.flatMap((nav) => nav(context));
    const under: Record<NavSection, ModuleNavLink[]> = { settings: [], system: [] };
    for (const entry of entries) {
        if (entry.under) under[entry.under].push(entry);
    }

    return { main: entries.filter((entry) => !entry.under), under };
}

/** Every link in the sidebar, submenus included, for the command palette. */
export function flatten(items: NavigationMenuItem[]): NavigationMenuItem[] {
    return items.flatMap((item) =>
        item.children?.length
            ? item.children.map((child) => ({
                  ...child,
                  icon: child.icon ?? item.icon,
                  label: child.label === item.label ? child.label : `${item.label} › ${child.label}`,
              }))
            : [item],
    );
}
