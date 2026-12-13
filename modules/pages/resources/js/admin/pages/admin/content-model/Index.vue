<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useSiteUrl } from '@/admin/lib/site';
import { useI18n } from '@/shared/i18n';
import type { DefinedType } from '@/shared/types';

defineProps<{
    types: DefinedType[];
    definedGlobals: Array<{ id: number; key: string; name: string; fields: number }>;
}>();

const { t } = useI18n();
const siteUrl = useSiteUrl();

const columns = computed<TableColumn<DefinedType>[]>(() => [
    { accessorKey: 'plural', header: t('Type') },
    { accessorKey: 'prefix', header: t('Address') },
    { accessorKey: 'fields', header: t('Fields') },
    { accessorKey: 'items', header: t('Items') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);
</script>

<template>
    <PageMeta :title="t('Content model')" />
    <PageActions>
        <UButton
            :label="t('New global')"
            icon="i-lucide-plus"
            color="neutral"
            variant="outline"
            to="/admin/content-model/globals/create"
        />
        <UButton :label="t('New content type')" icon="i-lucide-plus" to="/admin/content-model/create" />
    </PageActions>

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Content types this site adds to pages and posts, such as events or questions. Each gets its own list in the sidebar, its own address on the site and its own permissions, and its fields are checked like the built-in ones.',
            )
        }}
    </p>

    <UTable :data="types" :columns="columns" class="rounded-lg border border-default">
        <template #plural-cell="{ row }">
            <span class="flex items-center gap-2">
                <UIcon :name="row.original.icon" class="size-4 text-muted" />
                <ULink :to="`/admin/content/${row.original.key}`" class="font-medium text-highlighted">{{
                    row.original.plural
                }}</ULink>
            </span>
        </template>
        <template #prefix-cell="{ row }">
            <ULink :to="siteUrl(`/${row.original.prefix}`)" target="_blank" class="font-mono text-xs"
                >/{{ row.original.prefix }}</ULink
            >
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="`/admin/content-model/${row.original.id}/edit`"
                />
                <ConfirmDelete
                    v-if="row.original.items === 0"
                    :url="`/admin/content-model/${row.original.id}`"
                    :title="t('Remove the content type :name?', { name: row.original.plural })"
                    :description="t('Its sidebar entry, address and permissions go too.')"
                />
                <UTooltip
                    v-else
                    :text="t('Delete or move its :count items first.', { count: String(row.original.items) })"
                >
                    <UButton
                        icon="i-lucide-trash-2"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        disabled
                        :aria-label="t('Delete or move its :count items first.', { count: String(row.original.items) })"
                    />
                </UTooltip>
            </div>
        </template>
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">{{ t('No content types yet.') }}</p>
        </template>
    </UTable>

    <section class="mt-8">
        <h2 class="mb-1 text-sm font-semibold text-highlighted">{{ t('Globals') }}</h2>
        <p class="mb-3 max-w-3xl text-sm text-muted">
            {{
                t(
                    "One set of fields for the whole site, such as the company details or the footer text, filled in under Globals and shown by the site's templates.",
                )
            }}
        </p>
        <ul v-if="definedGlobals.length" class="divide-y divide-default rounded-lg border border-default text-sm">
            <li v-for="item in definedGlobals" :key="item.id" class="flex items-center gap-3 p-2 ps-3">
                <span class="font-medium text-highlighted">{{ item.name }}</span>
                <code class="text-xs text-muted">modules.pages.globals.{{ item.key }}</code>
                <span class="text-xs text-muted">{{ t(':count fields', { count: String(item.fields) }) }}</span>
                <span class="ms-auto flex gap-1">
                    <UButton
                        icon="i-lucide-pencil"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        :aria-label="t('Edit')"
                        :to="`/admin/content-model/globals/${item.id}/edit`"
                    />
                    <ConfirmDelete
                        :url="`/admin/content-model/globals/${item.id}`"
                        :title="t('Remove the global :name?', { name: item.name })"
                        :description="t('Its values go too, and templates that show it show nothing in its place.')"
                    />
                </span>
            </li>
        </ul>
        <p v-else class="text-sm text-muted">{{ t('No globals yet.') }}</p>
    </section>
</template>
