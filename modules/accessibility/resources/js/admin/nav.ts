import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (ACCESSIBILITY_ENABLED) to staff who can see pages. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.accessibility as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('pages.view')
        ? [
              {
                  label: t('Accessibility'),
                  icon: 'i-lucide-accessibility',
                  to: '/admin/accessibility',
                  under: '/admin/pages',
              },
          ]
        : [];

export default nav;
