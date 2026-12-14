import type { ModuleNav } from '@/admin/modules';

// After the content entries at the top of the sidebar (pages, posts, content types). The server
// checks the permission again on every route.
const nav: ModuleNav = ({ t, props }) =>
    props.auth.permissions.includes('media.manage')
        ? [{ label: t('Media'), icon: 'i-lucide-image', to: '/admin/media', content: 'last' }]
        : [];

export default nav;
