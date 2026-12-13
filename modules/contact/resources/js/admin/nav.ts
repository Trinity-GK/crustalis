import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (CONTACT_ENABLED) to staff with `contact.read`. The server still checks
// access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.contact as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('contact.read')
        ? [{ label: t('Messages'), ownLabel: t('Inbox'), icon: 'i-lucide-inbox', to: '/admin/messages' }]
        : [];

export default nav;
