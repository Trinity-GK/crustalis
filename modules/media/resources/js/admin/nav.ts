import type { ModuleNav } from '@/admin/modules';

// With the content entries at the top of the sidebar, after the pages module's. The server checks
// the permission again on every route.
const nav: ModuleNav = ({ t, props }) =>
    props.auth.permissions.includes('media.manage')
        ? [{ label: t('Media'), icon: 'i-lucide-image', to: '/admin/media', content: true }]
        : [];

export default nav;
