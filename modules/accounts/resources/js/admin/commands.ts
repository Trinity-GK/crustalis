import type { ModuleCommands } from '@/admin/modules';
import { route } from '@/shared/routes';

const commands: ModuleCommands = ({ t, props, go }) => ({
    actions: props.auth.can.manageUsers
        ? [
              {
                  label: t('Add user'),
                  icon: 'i-lucide-user-plus',
                  onSelect: () => go(route('accounts.admin.users.create')),
              },
          ]
        : [],
});

export default commands;
