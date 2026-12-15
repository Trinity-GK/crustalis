import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (REPORTS_ENABLED) to staff with its permission. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.reports as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('reports.manage')
        ? [{ label: t('Reports'), icon: 'i-lucide-flag', to: '/admin/reports' }]
        : [];

export default nav;
