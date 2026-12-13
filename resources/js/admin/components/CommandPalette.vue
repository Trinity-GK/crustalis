<script setup lang="ts">
// The admin's command palette (Ctrl+K / ⌘K, or the search button in the sidebar): jump to any screen,
// find what modules search for as you type (the pages module: pages by title), or start a common
// task. Modules add theirs in `resources/js/admin/commands.ts`.
import { router, usePage } from '@inertiajs/vue3';
import type { CommandPaletteGroup, CommandPaletteItem, NavigationMenuItem } from '@nuxt/ui';
import { refDebounced } from '@vueuse/core';
import { computed, ref, watch } from 'vue';
import { useSiteUrl } from '@/admin/lib/site';
import { useI18n } from '@/shared/i18n';
import { commands } from 'virtual:cms-modules/admin';
import { route } from '@/shared/routes';
import { useTheme } from '@/shared/theme';

const props = defineProps<{ navigation: NavigationMenuItem[] }>();
const open = defineModel<boolean>('open', { default: false });

const page = usePage();
const { t } = useI18n();
const siteUrl = useSiteUrl();
const { set: setTheme } = useTheme();

const searchTerm = ref('');
const typed = refDebounced(searchTerm, 200);
const can = computed(() => page.props.auth.can);

function go(url: string): void {
    open.value = false;
    router.visit(url);
}

const fromModules = commands.map((add) => add({ t, props: page.props, go }));
const searches = fromModules.flatMap((groups) => (groups.search ? [groups.search] : []));
const found = ref<Record<string, CommandPaletteItem[]>>({});
const finding = ref(false);

async function find(): Promise<void> {
    if (!open.value) return;
    const term = typed.value;
    finding.value = true;
    try {
        const results = await Promise.all(searches.map((search) => search.find(term)));
        found.value = Object.fromEntries(searches.map((search, index) => [search.id, results[index]]));
    } finally {
        finding.value = false;
    }
}

watch([open, typed], find);

const groups = computed<CommandPaletteGroup<CommandPaletteItem>[]>(() => [
    ...searches.map((search) => ({
        id: search.id,
        label: search.label,
        // The server already matched these; don't filter them again here.
        ignoreFilter: true,
        items: found.value[search.id] ?? [],
    })),
    {
        id: 'actions',
        label: t('Actions'),
        items: [
            ...fromModules.flatMap((groups) => groups.actions ?? []),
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
        :loading="finding"
        :placeholder="t('Search pages, screens and actions…')"
        shortcut="meta_k"
    />
</template>
