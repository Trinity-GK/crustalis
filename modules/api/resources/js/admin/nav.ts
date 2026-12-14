import type { ModuleNav } from '@/admin/modules';

// Under Settings while the module is on (API_ENABLED), for staff with its permission. The server
// still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.api as { enabled?: boolean } | undefined)?.enabled && props.auth.permissions.includes('api.manage')
        ? [{ label: t('API'), icon: 'i-lucide-plug', to: '/admin/api', under: 'settings' }]
        : [];

export default nav;
