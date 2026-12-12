import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (EMAIL_ENABLED): templates to staff who edit them, the
// sending log, suppressions, bounces and the MJML compiler to staff with `email.manage`. The server still checks
// access on every route.
const nav: ModuleNav = ({ t, props }) => {
    if (!(props.modules.email as { enabled?: boolean } | undefined)?.enabled) return [];
    const may = (permission: string): boolean => props.auth.permissions.includes(permission);
    const children = [
        ...(may('email.templates') ? [{ label: t('Templates'), to: '/admin/email' }] : []),
        ...(may('email.manage')
            ? [
                  { label: t('Sending log'), to: '/admin/email/sends' },
                  { label: t('Suppressions'), to: '/admin/email/suppressions' },
                  { label: t('Bounces'), to: '/admin/email/bounces' },
                  { label: t('MJML compiler'), to: '/admin/email/compiler' },
              ]
            : []),
    ];
    if (children.length === 0) return [];

    return [{ label: t('Email'), icon: 'i-lucide-mail', to: children[0].to, children }];
};

export default nav;
