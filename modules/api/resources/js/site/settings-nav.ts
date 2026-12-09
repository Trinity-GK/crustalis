import type { ModuleSettingsNav } from '@/site/modules';

// Listed in Settings while the module is on (API_ENABLED).
const nav: ModuleSettingsNav = ({ t, props }) =>
    (props.modules.api as { enabled?: boolean } | undefined)?.enabled
        ? [{ label: t('API tokens'), href: '/settings/api-tokens' }]
        : [];

export default nav;
