import type { ModuleNav } from '@/admin/modules';

// Everyone who opens the admin has their own notifications; the server checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.notifications as { enabled?: boolean } | undefined)?.enabled
        ? [{ label: t('Notifications'), icon: 'i-lucide-bell', to: '/admin/notifications' }]
        : [];

export default nav;
