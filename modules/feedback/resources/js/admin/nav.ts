import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (FEEDBACK_ENABLED) to staff who can see pages. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.feedback as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('pages.view')
        ? [
              {
                  label: t('Feedback'),
                  icon: 'i-lucide-message-circle-heart',
                  to: '/admin/feedback',
                  under: '/admin/pages',
              },
          ]
        : [];

export default nav;
