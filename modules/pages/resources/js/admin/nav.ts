import type { ModuleNav, ModuleNavEntry } from '@/admin/modules';

// The content screens at the top of the sidebar, and the content model under Settings. The server
// still checks access on every route.
const nav: ModuleNav = ({ t, props }) => {
    const can = props.auth.can;
    const content = (entry: Omit<ModuleNavEntry, 'content'>, allowed: boolean): ModuleNavEntry[] =>
        allowed ? [{ ...entry, content: true }] : [];

    return [
        ...content(
            { label: t('Pages'), icon: 'i-lucide-file-text', to: '/admin/pages', ownLabel: t('All pages') },
            can.managePages,
        ),
        ...content({ label: t('Posts'), icon: 'i-lucide-newspaper', to: '/admin/content/post' }, can.managePosts),
        // Content types modules add, those this person may view (PageHooks::content_types).
        ...props.auth.content_types.map((kind) => ({
            label: t(kind.plural),
            icon: kind.icon,
            to: `/admin/content/${kind.key}`,
            content: true,
        })),
        ...content({ label: t('Globals'), icon: 'i-lucide-globe', to: '/admin/globals' }, can.editGlobals),
        ...(can.manageContentModel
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
