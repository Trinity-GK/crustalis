import type { ModuleSettingsNav } from '@/site/modules';

// Listed in Settings while the module is on (MCP_ENABLED).
const nav: ModuleSettingsNav = ({ t, props }) =>
    (props.modules.mcp as { enabled?: boolean } | undefined)?.enabled
        ? [{ label: t('AI assistants'), href: '/settings/ai-assistants' }]
        : [];

export default nav;
