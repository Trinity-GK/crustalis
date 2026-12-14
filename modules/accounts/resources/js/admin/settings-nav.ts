import type { ModuleSettingsNav } from '@/admin/modules';
import { settingsOrder } from '@/shared/settings-order';

// Profile and password first, sessions and the data page last, around two-factor and the other
// modules' entries.
const nav: ModuleSettingsNav = ({ t }) => [
    { label: t('Profile'), icon: 'i-lucide-user', to: '/settings/profile', order: settingsOrder.profile },
    { label: t('Password'), icon: 'i-lucide-key-round', to: '/settings/password', order: settingsOrder.password },
    {
        label: t('Sessions'),
        icon: 'i-lucide-monitor-smartphone',
        to: '/settings/sessions',
        order: settingsOrder.sessions,
    },
    { label: t('Your data'), icon: 'i-lucide-database', to: '/settings/account', order: settingsOrder.data },
];

export default nav;
