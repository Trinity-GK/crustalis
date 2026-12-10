import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (CALENDAR_ENABLED) to staff who can see pages or posts. The server
// still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.calendar as { enabled?: boolean } | undefined)?.enabled &&
    (props.auth.permissions.includes('pages.view') || props.auth.permissions.includes('posts.view'))
        ? [{ label: t('Calendar'), icon: 'i-lucide-calendar-days', to: '/admin/calendar', under: '/admin/pages' }]
        : [];

export default nav;
