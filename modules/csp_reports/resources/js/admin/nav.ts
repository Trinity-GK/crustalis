import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (CSP_REPORTS_ENABLED) to staff with its permission. The server still
// checks access on the route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.csp_reports as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('csp_reports.view')
        ? [{ label: t('CSP reports'), icon: 'i-lucide-shield-alert', to: '/admin/csp-reports', under: 'system' }]
        : [];

export default nav;
