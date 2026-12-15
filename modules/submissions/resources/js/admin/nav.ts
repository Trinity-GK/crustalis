import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (SUBMISSIONS_ENABLED) to staff with its permission. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.submissions as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('submissions.manage')
        ? [{ label: t('Submissions'), icon: 'i-lucide-inbox', to: '/admin/submissions' }]
        : [];

export default nav;
