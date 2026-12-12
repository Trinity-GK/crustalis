import type { ModuleNav } from '@/admin/modules';

// Under Settings while the module is on (RATE_LIMITS_ENABLED), for staff with its permission. The
// server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.rate_limits as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('rate_limits.manage')
        ? [{ label: t('Rate limits'), icon: 'i-lucide-gauge', to: '/admin/rate-limits', under: 'settings' }]
        : [];

export default nav;
