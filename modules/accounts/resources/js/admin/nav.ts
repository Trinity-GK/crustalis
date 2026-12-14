import type { ModuleNav } from '@/admin/modules';

// Right after the content entries, as the first of the modules' main entries (accounts installs first).
const nav: ModuleNav = ({ t, props }) => [
    ...(props.auth.can.manageUsers ? [{ label: t('Users'), icon: 'i-lucide-users', to: '/admin/users' }] : []),
    ...(props.auth.can.manageRoles ? [{ label: t('Roles'), icon: 'i-lucide-shield', to: '/admin/roles' }] : []),
];

export default nav;
