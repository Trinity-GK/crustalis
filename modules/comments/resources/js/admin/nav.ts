import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (COMMENTS_ENABLED) to staff with its permission. The
// server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.comments as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('comments.moderate')
        ? [{ label: t('Comments'), icon: 'i-lucide-message-square', to: '/admin/comments' }]
        : [];

export default nav;
