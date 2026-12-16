import type { ModuleNav } from '@/admin/modules';

// The site's workflows, for staff who manage them (`assistant.manage`) while the module is on. The
// assistant itself is in the top bar (HeaderItem.vue). The server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.assistant as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('assistant.manage')
        ? [{ label: t('Assistant workflows'), icon: 'i-lucide-sparkles', to: '/admin/assistant/workflows' }]
        : [];

export default nav;
