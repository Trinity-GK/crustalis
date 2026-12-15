import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (PROFILES_ENABLED) to staff with its permission. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.profiles as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('profiles.manage')
        ? [{ label: t('Profiles'), icon: 'i-lucide-contact', to: '/admin/profiles' }]
        : [];

export default nav;
