import type { ModuleNav } from '@/admin/modules';

// For staff who may edit the menus; the server checks again on every route.
const nav: ModuleNav = ({ t, props }) =>
    props.modules.menus && props.auth.permissions.includes('menus.manage')
        ? [{ label: t('Menus'), icon: 'i-lucide-menu', to: '/admin/menus' }]
        : [];

export default nav;
