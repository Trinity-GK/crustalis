import type { ModuleNav } from '@/admin/modules';

// Shown to staff who may manage goals. The server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    props.auth.permissions.includes('analytics.goals')
        ? [{ label: t('Goals'), icon: 'i-lucide-target', to: '/admin/analytics/goals', under: 'system' }]
        : [];

export default nav;
