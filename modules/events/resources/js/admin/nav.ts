import type { ModuleNav } from '@/admin/modules';

// The sign-ups, for staff with `events.manage`. The events themselves are a content type, with
// their own entry. The server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.events as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('events.manage')
        ? [{ label: t('Event sign-ups'), icon: 'i-lucide-clipboard-list', to: '/admin/events' }]
        : [];

export default nav;
