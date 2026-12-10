import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (REDIRECTS_ENABLED) to staff with its permission. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.redirects as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('redirects.manage')
        ? [
              {
                  label: t('Redirects'),
                  icon: 'i-lucide-corner-up-right',
                  to: '/admin/redirects',
                  children: [
                      { label: t('Redirects'), to: '/admin/redirects' },
                      { label: t('404 log'), to: '/admin/not-found' },
                  ],
              },
          ]
        : [];

export default nav;
