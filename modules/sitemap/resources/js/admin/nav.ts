import type { ModuleNav } from '@/admin/modules';

// Under Settings while the module is on (SITEMAP_ENABLED), for staff with its permission. The server
// still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.sitemap as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('sitemap.manage')
        ? [{ label: t('Sitemap'), icon: 'i-lucide-map', to: '/admin/sitemap', under: 'settings' }]
        : [];

export default nav;
