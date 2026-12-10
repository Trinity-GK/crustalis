import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (WEBHOOKS_ENABLED) to staff with `settings.manage`. The server still checks
// access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.webhooks as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('settings.manage')
        ? [{ label: t('Webhooks'), icon: 'i-lucide-webhook', to: '/admin/webhooks', under: 'settings' }]
        : [];

export default nav;
