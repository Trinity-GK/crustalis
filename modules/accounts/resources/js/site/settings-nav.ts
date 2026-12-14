import type { ModuleSettingsNav } from '@/site/modules';
import { settingsOrder } from '@/shared/settings-order';

// Profile and password first, sessions and the data page last, around two-factor and the other
// modules' entries.
const nav: ModuleSettingsNav = ({ t }) => [
    { label: t('Profile'), href: '/settings/profile', order: settingsOrder.profile },
    { label: t('Password'), href: '/settings/password', order: settingsOrder.password },
    { label: t('Sessions and devices'), href: '/settings/sessions', order: settingsOrder.sessions },
    { label: t('Your data'), href: '/settings/account', order: settingsOrder.data },
];

export default nav;
