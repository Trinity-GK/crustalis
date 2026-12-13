import type { ModuleSettingsNav } from '@/site/modules';

// Listed in Settings while the module is on (PASSKEYS_ENABLED) and this site's address can take
// passkeys.
const nav: ModuleSettingsNav = ({ t, props }) =>
    props.modules.passkeys ? [{ label: t('Passkeys'), href: '/settings/passkeys' }] : [];

export default nav;
