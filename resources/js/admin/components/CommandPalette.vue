<script setup lang="ts">
// The admin's command palette (Ctrl+K / ⌘K, or the search button in the sidebar): jump to any screen,
// open a page by its title, or start a common task. Pages come from the server as you type
// (admin.page_search.index), so the palette finds pages that aren't on the screen.
import { router, useHttp, usePage } from '@inertiajs/vue3';
import type { CommandPaletteGroup, CommandPaletteItem, NavigationMenuItem } from '@nuxt/ui';
import { refDebounced } from '@vueuse/core';
import { computed, ref, watch } from 'vue';
import { useSiteUrl } from '@/admin/lib/site';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { PageHit } from '@/shared/types';
import { useTheme } from '@/shared/theme';

const props = defineProps<{ navigation: NavigationMenuItem[] }>();
const open = defineModel<boolean>('open', { default: false });

const page = usePage();
const { t } = useI18n();
const siteUrl = useSiteUrl();
const { set: setTheme } = useTheme();

const searchTerm = ref('');
const typed = refDebounced(searchTerm, 200);
const hits = ref<PageHit[]>([]);
const search = useHttp<{ search: string }, PageHit[]>('get', route('pages.admin.page_search.index'), { search: '' });

const can = computed(() => page.props.auth.can);
const may = (permission: string) => page.props.auth.permissions.includes(permission);

async function findPages(): Promise<void> {
    if (!open.value || !can.value.managePages) return;
    search.search = typed.value;
    hits.value = await search.submit();
}

watch([open, typed], findPages);

function go(url: string): void {
    open.value = false;
    router.visit(url);
}

const groups = computed<CommandPaletteGroup<CommandPaletteItem>[]>(() => [
    {
        id: 'pages',
        label: t('Pages'),
        // The server already matched these; don't filter them again here.
        ignoreFilter: true,
        items: hits.value.map((hit) => ({
            label: hit.title,
            suffix: hit.status === 'draft' ? t('Draft') : undefined,
            icon: 'i-lucide-file-text',
            onSelect: () =>
                go(
                    hit.content_type === 'page'
                        ? route('pages.admin.pages.edit', { page: hit.id })
                        : route('pages.admin.entries.edit', { content_type: hit.content_type, page: hit.id }),
                ),
        })),
    },
    {
        id: 'actions',
        label: t('Actions'),
        items: [
            ...(may('pages.create')
                ? [
                      {
                          label: t('New page'),
                          icon: 'i-lucide-file-plus',
                          onSelect: () => go(route('pages.admin.pages.create')),
                      },
                  ]
                : []),
            ...(can.value.manageMedia
                ? [
                      {
                          label: t('Upload media'),
                          icon: 'i-lucide-upload',
                          onSelect: () => go(route('admin.media.index')),
                      },
                  ]
                : []),
            ...(can.value.manageUsers
                ? [
                      {
                          label: t('Add user'),
                          icon: 'i-lucide-user-plus',
                          onSelect: () => go(route('admin.users.create')),
                      },
                  ]
                : []),
            {
                label: t('View site'),
                icon: 'i-lucide-external-link',
                onSelect: () => {
                    open.value = false;
                    window.open(siteUrl('/'), '_blank', 'noopener');
                },
            },
            { label: t('Light'), icon: 'i-lucide-sun', onSelect: () => setTheme('light') },
            { label: t('Dark'), icon: 'i-lucide-moon', onSelect: () => setTheme('dark') },
        ],
    },
    {
        id: 'navigation',
        label: t('Go to'),
        items: props.navigation
            .filter((item) => typeof item.to === 'string' && item.target !== '_blank')
            .map((item) => ({
                label: item.label,
                icon: item.icon,
                onSelect: () => go(item.to as string),
            })),
    },
]);
</script>

<template>
    <UDashboardSearch
        v-model:open="open"
        v-model:search-term="searchTerm"
        :groups="groups"
        :color-mode="false"
        :loading="search.processing"
        :placeholder="t('Search pages, screens and actions…')"
        shortcut="meta_k"
    />
</template>
