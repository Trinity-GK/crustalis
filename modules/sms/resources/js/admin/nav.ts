import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (SMS_ENABLED) to staff who may see the site's texts. Each
// person's own number is reached from their notifications page. The server still checks access.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.sms as { enabled?: boolean } | undefined)?.enabled && props.auth.permissions.includes('sms.manage')
        ? [{ label: t('Text messages'), icon: 'i-lucide-message-square-text', to: '/admin/sms', under: 'system' }]
        : [];

export default nav;
