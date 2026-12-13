<script setup lang="ts">
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { router } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import { route } from '@/shared/routes';
import type { CmsPage, Paginated } from '@/shared/types';
import { useI18n } from '@/shared/i18n';
import LocalTime from '@/shared/components/LocalTime.vue';

defineProps<{
    pages: Paginated<CmsPage & { deleted_at: string }>;
    kinds: Record<number, { type: string; address: string }>;
    trashDays: number;
}>();

const { t } = useI18n();

const columns = computed<TableColumn<CmsPage & { deleted_at: string }>[]>(() => [
    { accessorKey: 'title', header: t('Title') },
    { accessorKey: 'deleted_at', header: t('Deleted') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);

function restore(page: CmsPage): void {
    router.put(route('pages.admin.trashed_pages.update', { page: page.id }), {}, { preserveScroll: true });
}
</script>

<template>
    <PageMeta :title="t('Trash')" />
    <PageActions>
        <UButton
            :label="t('Back to pages')"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="outline"
            to="/admin/pages"
        />
    </PageActions>

    <p class="mb-4 text-sm text-muted">
        {{ t('Pages, posts and entries here are deleted for good after :days days.', { days: trashDays }) }}
    </p>

    <UTable
        :data="pages.data"
        :columns="columns"
        :empty="t('The trash is empty.')"
        class="rounded-lg border border-default"
    >
        <template #title-cell="{ row }">
            <div>
                <p class="font-medium text-highlighted">{{ row.original.title }}</p>
                <p class="text-xs text-muted">
                    {{ t(kinds[row.original.id]?.type ?? 'Page') }} · {{ kinds[row.original.id]?.address }}
                </p>
            </div>
        </template>
        <template #deleted_at-cell="{ row }">
            <LocalTime :value="row.original.deleted_at" class="text-muted" />
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    :label="t('Restore')"
                    icon="i-lucide-undo-2"
                    color="neutral"
                    variant="outline"
                    size="sm"
                    @click="restore(row.original)"
                />
                <ConfirmDelete
                    :url="route('pages.admin.trashed_pages.destroy', { page: row.original.id })"
                    :title="t('Delete “:title” for good?', { title: row.original.title })"
                    :description="
                        t('The page and its revision history are removed permanently. This can\'t be undone.')
                    "
                />
            </div>
        </template>
    </UTable>

    <div v-if="pages.last_page > 1" class="mt-4 flex justify-center">
        <UPagination
            :page="pages.current_page"
            :total="pages.total"
            :items-per-page="20"
            :to="(page: number) => `/admin/pages/trash?page=${page}`"
        />
    </div>
</template>
