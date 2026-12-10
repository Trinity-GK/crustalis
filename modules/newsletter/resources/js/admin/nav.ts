import type { ModuleNav } from '@/admin/modules';

// Shown while the server serves the module (NEWSLETTER_ENABLED) to staff with its permission. The
// server still checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.newsletter as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('newsletter.manage')
        ? [
              {
                  label: t('Newsletter'),
                  icon: 'i-lucide-mail',
                  to: '/admin/newsletter',
                  children: [
                      { label: t('Subscribers'), to: '/admin/newsletter' },
                      { label: t('Campaigns'), to: '/admin/newsletter/campaigns' },
                  ],
              },
          ]
        : [];

export default nav;
