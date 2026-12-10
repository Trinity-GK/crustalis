import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (FORMS_ENABLED) to staff with its permission. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.forms as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('forms.manage')
        ? [{ label: t('Forms'), icon: 'i-lucide-clipboard-list', to: '/admin/forms', under: '/admin/messages' }]
        : [];

export default nav;
