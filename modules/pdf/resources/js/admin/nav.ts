import type { ModuleNav } from '@/admin/modules';

// Shown while the server makes PDFs (PDF_ENABLED) to staff who may change the templates. The server
// still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.pdf as { enabled?: boolean } | undefined)?.enabled && props.auth.permissions.includes('pdf.manage')
        ? [{ label: t('PDF templates'), icon: 'i-lucide-file-text', to: '/admin/pdf', under: 'system' }]
        : [];

export default nav;
