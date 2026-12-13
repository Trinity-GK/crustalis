import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (FEATURE_FLAGS_ENABLED) to staff with its permission. The server
// still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.feature_flags as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('feature_flags.manage')
        ? [{ label: t('Flags'), icon: 'i-lucide-toggle-right', to: '/admin/feature-flags', under: 'system' }]
        : [];

export default nav;
