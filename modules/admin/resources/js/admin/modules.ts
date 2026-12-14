// Sidebar entries from installed modules. A module adds them in
// `modules/<name>/resources/js/admin/nav.ts`, which default-exports a `ModuleNav`.
import type { CommandPaletteItem, NavigationMenuItem } from '@nuxt/ui';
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
     * entry's own screen here too, usually first, by a name other than the entry's.
     */
    children?: ModuleNavLink[];
    /**
     * What its own screen is called in the submenu it gets when other entries are filed `under` it
     * (Pages → All pages), so the submenu doesn't open with the entry's name again. Defaults to `label`.
     */
    ownLabel?: string;
    /**
     * Shown in a submenu instead of as a main entry: a core group's, or the entry at that address
     * (a core screen such as `/admin/pages`, or another module's), which then gets a submenu. If
     * that entry isn't shown (its module is off, say), this one is a main entry after all.
     */
    under?: NavSection | `/admin/${string}`;
    /**
     * Content editors work on (pages, posts): shown at the top of the sidebar, before Users. `'last'`
     * puts it after the other content entries whatever the install order (the media library).
     */
    content?: boolean | 'last';
}

/** Given the translator and the shared props, the entries to show (permissions are checked again on the server). */
export type ModuleNav = (context: { t: (text: string) => string; props: SharedProps }) => ModuleNavEntry[];

/** What a module adds to the command palette: things found as staff type, and common tasks. */
export interface ModuleCommandGroups {
    /** A group of its own for what the server finds for the typed text (already matched there). */
    search?: { id: string; label: string; find: (term: string) => Promise<CommandPaletteItem[]> };
    /** Entries for the Actions group, such as "New page". */
    actions?: CommandPaletteItem[];
}

/**
 * `modules/<name>/resources/js/admin/commands.ts` default-exports one. It runs in the palette's
 * setup, so it may use composables such as `useHttp`; `go` closes the palette and visits a URL.
 */
export type ModuleCommands = (context: {
    t: (text: string) => string;
    props: SharedProps;
    go: (url: string) => void;
}) => ModuleCommandGroups;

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

/** The modules' entries: content entries, other main entries, and those filed under another entry or group. */
export function moduleEntries(
    navs: ModuleNav[],
    context: Parameters<ModuleNav>[0],
): { content: ModuleNavEntry[]; main: ModuleNavEntry[]; under: Map<string, ModuleNavEntry[]> } {
    const content: ModuleNavEntry[] = [];
    const main: ModuleNavEntry[] = [];
    const under = new Map<string, ModuleNavEntry[]>();
    for (const entry of navs.flatMap((nav) => nav(context))) {
        if (entry.under) under.set(entry.under, [...(under.get(entry.under) ?? []), entry]);
        else if (entry.content) content.push(entry);
        else main.push(entry);
    }

    // A stable sort: the `'last'` entries move to the end, each group in install order.
    content.sort((a, b) => Number(a.content === 'last') - Number(b.content === 'last'));

    return { content, main, under };
}

/**
 * Files the entries `under` names into the main entries at those addresses, as submenus; entries
 * whose target isn't shown stay main entries, at the end.
 */
export function fileUnder(main: ModuleNavEntry[], under: Map<string, ModuleNavEntry[]>): ModuleNavEntry[] {
    const filed = main.map((entry) => {
        const extra = under.get(entry.to);
        if (!extra) return entry;
        const own = entry.children ?? [{ label: entry.ownLabel ?? entry.label, icon: entry.icon, to: entry.to }];
        return { ...entry, children: [...own, ...extra] };
    });
    const targets = new Set(main.map((entry) => entry.to));
    const orphans = [...under.entries()]
        .filter(([target]) => target.startsWith('/') && !targets.has(target))
        .flatMap(([, entries]) => entries)
        .map((entry) => ({ ...entry, under: undefined }));

    return [...filed, ...orphans];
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

/** An account settings entry a module adds (`resources/js/admin/settings-nav.ts`). */
export interface ModuleSettingsEntry {
    label: string;
    icon: string;
    to: string;
    /** Where it sits: see `settingsOrder` in `@/shared/settings-order` (default between two-factor and sessions). */
    order?: number;
}

/** Given the translator and the shared props, the entries to show (the server still checks access). */
export type ModuleSettingsNav = (context: { t: (text: string) => string; props: SharedProps }) => ModuleSettingsEntry[];
