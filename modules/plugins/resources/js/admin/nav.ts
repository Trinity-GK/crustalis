import type { ModuleNav, ModuleNavEntry, NavSection } from '@/admin/modules';

interface PluginLink {
    label: string;
    to: string;
    icon: string;
    permission: string | null;
    under: NavSection | null;
}

// Admin → Plugins for staff who manage them, then the sidebar links of the plugins switched on for
// this site (modules/plugins/src/lib.rs, shared_props), already in the viewer's language. The
// server still checks access on every route.
const nav: ModuleNav = ({ t, props }) => {
    const state = props.modules.plugins as { enabled?: boolean; links?: PluginLink[] } | undefined;
    if (!state?.enabled) return [];

    const entries: ModuleNavEntry[] = [];
    if (props.auth.permissions.includes('plugins.manage')) {
        entries.push({ label: t('Plugins'), icon: 'i-lucide-puzzle', to: '/admin/plugins', under: 'system' });
    }
    for (const link of state.links ?? []) {
        if (link.permission && !props.auth.permissions.includes(link.permission)) continue;
        entries.push({ label: link.label, icon: link.icon, to: link.to, under: link.under ?? undefined });
    }

    return entries;
};

export default nav;
