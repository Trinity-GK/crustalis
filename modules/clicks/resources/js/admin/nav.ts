import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (CLICKS_ENABLED) to staff who may see visitors' paths.
// The server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.clicks as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('clicks.view')
        ? [{ label: t('Clicks'), icon: 'i-lucide-mouse-pointer-click', to: '/admin/clicks' }]
        : [];

export default nav;
