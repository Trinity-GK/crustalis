import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the examples (EXAMPLES_ENABLED), to everyone who can open the admin.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.examples as { enabled?: boolean } | undefined)?.enabled
        ? [{ label: t('Examples'), icon: 'i-lucide-flask-conical', to: '/admin/examples', under: 'system' }]
        : [];

export default nav;
