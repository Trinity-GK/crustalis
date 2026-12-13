import { useHttp } from '@inertiajs/vue3';
import type { ModuleCommands } from '@/admin/modules';
import { route } from '@/shared/routes';
import type { PageHit } from '@/shared/types';

// Pages and entries by title, found on the server as staff type, and "New page".
const commands: ModuleCommands = ({ t, props, go }) => {
    const search = useHttp<{ search: string }, PageHit[]>('get', route('pages.admin.page_search.index'), {
        search: '',
    });

    return {
        search: {
            id: 'pages',
            label: t('Pages'),
            find: async (term) => {
                if (!props.auth.permissions.includes('pages.view')) return [];
                search.search = term;
                const hits = await search.submit();
                return hits.map((hit) => ({
                    label: hit.title,
                    suffix: hit.status === 'draft' ? t('Draft') : undefined,
                    icon: 'i-lucide-file-text',
                    onSelect: () =>
                        go(
                            hit.content_type === 'page'
                                ? route('pages.admin.pages.edit', { page: hit.id })
                                : route('pages.admin.entries.edit', { content_type: hit.content_type, page: hit.id }),
                        ),
                }));
            },
        },
        actions: props.auth.permissions.includes('pages.create')
            ? [
                  {
                      label: t('New page'),
                      icon: 'i-lucide-file-plus',
                      onSelect: () => go(route('pages.admin.pages.create')),
                  },
              ]
            : [],
    };
};

export default commands;
