import type { ModuleNav } from '@/admin/modules';

// Every code on the site, for staff with qr_codes.manage. Editors make a page's codes in its editor.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.qr_codes as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('qr_codes.manage')
        ? [{ label: t('QR codes'), icon: 'i-lucide-qr-code', to: '/admin/qr-codes', under: '/admin/pages' }]
        : [];

export default nav;
