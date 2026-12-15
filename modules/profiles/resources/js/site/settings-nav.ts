import type { ModuleSettingsNav } from '@/site/modules';

// Listed in Settings while the module is on (PROFILES_ENABLED).
const nav: ModuleSettingsNav = ({ t, props }) =>
    (props.modules.profiles as { enabled?: boolean } | undefined)?.enabled
        ? [{ label: t('Public profile'), href: '/settings/public-profile' }]
        : [];

export default nav;
