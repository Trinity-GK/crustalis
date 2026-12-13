import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (BOOKINGS_ENABLED) to staff with its permission. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.bookings as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('bookings.manage')
        ? [{ label: t('Bookings'), icon: 'i-lucide-calendar-clock', to: '/admin/bookings' }]
        : [];

export default nav;
