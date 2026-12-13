import type { ModuleNav } from '@/admin/modules';

// Shown while the module is on (INSIGHTS_ENABLED) to staff with its permission. The server still
// checks access on every route.
const nav: ModuleNav = ({ t, props }) =>
    (props.modules.insights as { enabled?: boolean } | undefined)?.enabled &&
    props.auth.permissions.includes('insights.view')
        ? [
              { label: t('Insights'), icon: 'i-lucide-activity', to: '/admin/insights', under: 'system' },
              { label: t('Log'), icon: 'i-lucide-scroll-text', to: '/admin/insights/logs', under: 'system' },
          ]
        : [];

export default nav;
