import type { ModuleSettingsNav } from '@/admin/modules';

// Listed in account settings while the module is on (PASSKEYS_ENABLED) and this site's address can
// take passkeys.
const nav: ModuleSettingsNav = ({ t, props }) =>
    props.modules.passkeys ? [{ label: t('Passkeys'), icon: 'i-lucide-fingerprint', to: '/settings/passkeys' }] : [];

export default nav;
