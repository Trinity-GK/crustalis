import type { ModuleNav, ModuleNavEntry } from '@/admin/modules';
import type { ContentType } from '@/shared/types';

// The content screens at the top of the sidebar, and the content model under Settings. The server
// still checks access on every route.
const nav: ModuleNav = ({ t, props }) => {
    const may = (permission: string) => props.auth.permissions.includes(permission);
    const shared = props.modules.pages as { content_types?: ContentType[] } | undefined;
    const content = (entry: Omit<ModuleNavEntry, 'content'>, allowed: boolean): ModuleNavEntry[] =>
        allowed ? [{ ...entry, content: true }] : [];

    return [
        ...content(
            { label: t('Pages'), icon: 'i-lucide-file-text', to: '/admin/pages', ownLabel: t('All pages') },
            may('pages.view'),
        ),
        ...content({ label: t('Posts'), icon: 'i-lucide-newspaper', to: '/admin/content/post' }, may('posts.view')),
        // Content types modules add, those this person may view (PageHooks::content_types).
        ...(shared?.content_types ?? []).map((kind) => ({
            label: t(kind.plural),
            icon: kind.icon,
            to: `/admin/content/${kind.key}`,
            content: true,
        })),
        ...content({ label: t('Globals'), icon: 'i-lucide-globe', to: '/admin/globals' }, may('globals.edit')),
        ...(may('content_model.manage')
            ? [
                  {
                      label: t('Content model'),
                      icon: 'i-lucide-shapes',
                      to: '/admin/content-model',
                      under: 'settings' as const,
                  },
              ]
            : []),
    ];
};

export default nav;
