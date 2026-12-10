import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (IMPORT_ENABLED) to staff with `import.content`. The server still checks
// access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.import as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('import.content')
        ? [{ label: t('Import'), icon: 'i-lucide-file-up', to: '/admin/imports', under: 'system' }]
        : [];

export default nav;
