import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (LINK_CHECKER_ENABLED) to staff who can see pages. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.link_checker as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('pages.view')
        ? [{ label: t('Broken links'), icon: 'i-lucide-unlink', to: '/admin/links', under: '/admin/pages' }]
        : [];

export default nav;
