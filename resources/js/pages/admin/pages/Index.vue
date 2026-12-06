<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import ConfirmDelete from '@/components/admin/ConfirmDelete.vue';
import AdminLayout from '@/layouts/AdminLayout.vue';
import type { CmsPage, Paginated } from '@/types';

defineProps<{ pages: Paginated<CmsPage> }>();

const columns: TableColumn<CmsPage>[] = [
    { accessorKey: 'title', header: 'Title' },
    { accessorKey: 'slug', header: 'Slug' },
    { accessorKey: 'status', header: 'Status' },
    { accessorKey: 'updated_at', header: 'Updated' },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
];
</script>

<template>
    <AdminLayout title="Pages">
        <template #actions>
            <UButton label="New page" icon="i-lucide-plus" to="/admin/pages/create" />
        </template>

        <UTable :data="pages.data" :columns="columns" empty="No pages yet." class="rounded-lg border border-default">
            <template #title-cell="{ row }">
                <span class="font-medium text-highlighted">{{ row.original.title }}</span>
            </template>
            <template #slug-cell="{ row }">
                <span class="text-muted">/pages/{{ row.original.slug }}</span>
            </template>
            <template #status-cell="{ row }">
                <UBadge
                    :color="row.original.status === 'published' ? 'success' : 'warning'"
                    variant="subtle"
                    class="capitalize"
                    :label="row.original.status"
                />
            </template>
            <template #updated_at-cell="{ row }">
                <span class="text-muted">{{ new Date(row.original.updated_at).toLocaleString() }}</span>
            </template>
            <template #actions-cell="{ row }">
                <div class="flex justify-end gap-1">
                    <UButton
                        icon="i-lucide-eye"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        aria-label="View"
                        :to="`/pages/${row.original.slug}`"
                    />
                    <UButton
                        icon="i-lucide-pencil"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        aria-label="Edit"
                        :to="`/admin/pages/${row.original.id}/edit`"
                    />
                    <ConfirmDelete
                        :url="`/admin/pages/${row.original.id}`"
                        :title="`Delete “${row.original.title}”?`"
                        description="This page will be removed permanently."
                    />
                </div>
            </template>
        </UTable>

        <div v-if="pages.last_page > 1" class="mt-4 flex justify-center">
            <UPagination
                :page="pages.current_page"
                :total="pages.total"
                :items-per-page="20"
                :to="(page: number) => `/admin/pages?page=${page}`"
            />
        </div>
    </AdminLayout>
</template>
