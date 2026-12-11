import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (EMAIL_ENABLED) to staff who may edit templates. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.email as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('email.templates')
        ? [{ label: t('Email'), icon: 'i-lucide-mail', to: '/admin/email' }]
        : [];

export default nav;
