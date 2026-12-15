import type { ModuleSettingsNav } from '@/site/modules';

// Listed in Settings while the module is on (SUBMISSIONS_ENABLED): a member's own entries.
const nav: ModuleSettingsNav = ({ t, props }) =>
    (props.modules.submissions as { enabled?: boolean } | undefined)?.enabled
        ? [{ label: t('Your submissions'), href: '/submissions' }]
        : [];

export default nav;
