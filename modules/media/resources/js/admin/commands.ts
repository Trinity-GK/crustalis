import type { ModuleCommands } from '@/admin/modules';
import { route } from '@/shared/routes';

// "Upload media" opens the library, whose drop zone takes the files.
const commands: ModuleCommands = ({ t, props, go }) => ({
    actions: props.auth.permissions.includes('media.manage')
        ? [{ label: t('Upload media'), icon: 'i-lucide-upload', onSelect: () => go(route('media.admin.media.index')) }]
        : [],
});

export default commands;
