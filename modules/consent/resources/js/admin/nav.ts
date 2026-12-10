import type { ModuleNav } from '@/admin/modules';

// Under Settings, for staff who may change settings; the server checks again on every route.
const nav: ModuleNav = ({ t, props }) =>
    props.modules.consent && props.auth.can.manageSettings
        ? [{ label: t('Scripts'), icon: 'i-lucide-code', to: '/admin/scripts', under: 'settings' }]
        : [];

export default nav;
