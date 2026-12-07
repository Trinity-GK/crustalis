<script setup lang="ts">
import { router, useForm } from '@inertiajs/vue3';
import type { TabsItem } from '@nuxt/ui';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { EditableMenuItem } from '@/shared/types';

const props = defineProps<{
    menu: string;
    items: EditableMenuItem[];
    pages: { id: number; title: string; status: string }[];
    languages: string[];
}>();

const { t } = useI18n();

const tabs = computed<TabsItem[]>(() => [
    { label: t('Main menu'), value: 'main', icon: 'i-lucide-panel-top' },
    { label: t('Footer menu'), value: 'footer', icon: 'i-lucide-panel-bottom' },
]);

function switchMenu(menu: string | number): void {
    router.get(route('admin.menu_items.index'), { menu: String(menu) }, { preserveScroll: true });
}

function languageName(code: string): string {
    return (LANGUAGE_NAMES as Record<string, string>)[code] ?? code;
}

// --- The add / edit form ------------------------------------------------------------------------

type LinkKind = 'page' | 'url';

const editing = ref<EditableMenuItem | null>(null);
const kind = ref<LinkKind>('page');

const blank = () => ({
    menu: props.menu,
    label: '',
    labels: Object.fromEntries(props.languages.map((code) => [code, ''])) as Record<string, string>,
    page_id: null as number | null,
    url: '',
    new_tab: false,
});

const draft = useForm(blank());

const pageItems = computed(() =>
    props.pages.map((page) => ({
        label: page.status === 'draft' ? `${page.title} (${t('Draft')})` : page.title,
        value: page.id,
    })),
);

function startNew(): void {
    editing.value = null;
    kind.value = 'page';
    draft.defaults(blank());
    draft.reset();
    draft.clearErrors();
}

function startEdit(entry: EditableMenuItem): void {
    editing.value = entry;
    kind.value = entry.pageId ? 'page' : 'url';
    draft.defaults({
        menu: entry.menu,
        label: entry.label,
        labels: Object.fromEntries(props.languages.map((code) => [code, entry.labels[code] ?? ''])),
        page_id: entry.pageId,
        url: entry.url ?? '',
        new_tab: entry.newTab,
    });
    draft.reset();
    draft.clearErrors();
}

// Kept out of the template: a `//` inside a template attribute trips vue-tsc's generated code.
const urlPlaceholder = 'https://';
const urlHelp = computed(() => t('A path like /contact, or https://… or mailto:…'));

const kinds = computed(() => [
    { label: t('Page'), value: 'page' },
    { label: t('Link'), value: 'url' },
]);

// Picking a page fills in its title as the label, if there isn't one yet.
const pageChoice = computed<number | undefined>({
    get: () => draft.page_id ?? undefined,
    set: (id) => {
        draft.page_id = id ?? null;
        const page = props.pages.find((candidate) => candidate.id === id);
        if (page && !draft.label) draft.label = page.title;
    },
});

function save(): void {
    draft.transform((data) => ({
        ...data,
        page_id: kind.value === 'page' ? data.page_id : null,
        url: kind.value === 'url' ? data.url : '',
    }));

    const options = { preserveScroll: true, onSuccess: startNew };

    if (editing.value) {
        draft.put(route('admin.menu_items.update', { menu_item: editing.value.id }), options);
    } else {
        draft.post(route('admin.menu_items.store'), options);
    }
}

function move(entry: EditableMenuItem, direction: 'up' | 'down'): void {
    router.put(
        route('admin.menu_item_positions.update', { menu_item: entry.id }),
        { direction },
        { preserveScroll: true },
    );
}

function target(entry: EditableMenuItem): string {
    if (entry.pageId) return entry.pageTitle ? t('Page: :title', { title: entry.pageTitle }) : t('Page removed');
    return entry.url ?? '';
}
</script>

<template>
    <PageMeta :title="t('Menus')" />

    <UTabs
        :model-value="menu"
        :items="tabs"
        variant="link"
        :content="false"
        class="mb-6"
        @update:model-value="switchMenu"
    />

    <div class="grid max-w-5xl gap-6 lg:grid-cols-[1fr_22rem]">
        <UCard :ui="{ body: 'p-0 sm:p-0' }">
            <ul class="divide-y divide-default">
                <li v-for="(entry, index) in items" :key="entry.id" class="flex items-center gap-3 px-4 py-3">
                    <div class="min-w-0 flex-1">
                        <p class="truncate font-medium">
                            {{ entry.label }}
                            <UIcon v-if="entry.newTab" name="i-lucide-external-link" class="ml-1 size-3.5 text-muted" />
                        </p>
                        <p class="truncate text-sm text-muted">{{ target(entry) }}</p>
                    </div>
                    <UButton
                        icon="i-lucide-arrow-up"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        :disabled="index === 0"
                        :aria-label="t('Move up')"
                        @click="move(entry, 'up')"
                    />
                    <UButton
                        icon="i-lucide-arrow-down"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        :disabled="index === items.length - 1"
                        :aria-label="t('Move down')"
                        @click="move(entry, 'down')"
                    />
                    <UButton
                        icon="i-lucide-pencil"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        :aria-label="t('Edit')"
                        @click="startEdit(entry)"
                    />
                    <ConfirmDelete
                        :url="route('admin.menu_items.destroy', { menu_item: entry.id })"
                        :title="t('Remove “:label” from the menu?', { label: entry.label })"
                        :description="t('The page it links to stays as it is.')"
                    />
                </li>
                <li v-if="items.length === 0" class="px-4 py-10 text-center text-sm text-muted">
                    {{
                        menu === 'main'
                            ? t('Empty: the site shows a Home link until you add items.')
                            : t('No links yet.')
                    }}
                </li>
            </ul>
        </UCard>

        <UCard>
            <template #header>
                <div class="flex items-center justify-between">
                    <p class="font-medium">{{ editing ? t('Edit item') : t('Add an item') }}</p>
                    <UButton
                        v-if="editing"
                        :label="t('Cancel')"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        @click="startNew"
                    />
                </div>
            </template>

            <form class="space-y-4" @submit.prevent="save">
                <URadioGroup v-model="kind" orientation="horizontal" :items="kinds" />

                <UFormField v-if="kind === 'page'" :label="t('Page')" name="page_id" :error="draft.errors.page_id">
                    <USelectMenu
                        v-model="pageChoice"
                        :items="pageItems"
                        value-key="value"
                        :placeholder="t('Choose a page')"
                        class="w-full"
                    />
                </UFormField>
                <UFormField v-else :label="t('Link')" name="url" :help="urlHelp" :error="draft.errors.url">
                    <UInput v-model="draft.url" class="w-full" :placeholder="urlPlaceholder" />
                </UFormField>

                <UFormField :label="t('Label')" name="label" required :error="draft.errors.label">
                    <UInput v-model="draft.label" class="w-full" maxlength="80" />
                </UFormField>

                <UFormField
                    v-for="code in languages"
                    :key="code"
                    :label="t('Label in :language', { language: languageName(code) })"
                    :name="`labels.${code}`"
                    :help="t('Leave empty to use the label above.')"
                >
                    <UInput v-model="draft.labels[code]" class="w-full" maxlength="80" />
                </UFormField>

                <UCheckbox v-model="draft.new_tab" :label="t('Open in a new tab')" />

                <UButton
                    type="submit"
                    :label="editing ? t('Save item') : t('Add item')"
                    :loading="draft.processing"
                    block
                />
            </form>
        </UCard>
    </div>
</template>
