import type { ModuleNav } from '@/admin/modules';

// Under Settings while the module is on (RESPONSE_CACHE_ENABLED), for staff with its permission. The
// server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.response_cache as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('response_cache.manage')
        ? [{ label: t('Response cache'), icon: 'i-lucide-zap', to: '/admin/response-cache', under: 'settings' }]
        : [];

export default nav;
