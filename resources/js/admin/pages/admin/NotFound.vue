<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import type { TableColumn } from '@nuxt/ui';
import { router } from '@inertiajs/vue3';
import { computed } from 'vue';
import type { NotFoundPath, Paginated } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

defineProps<{ paths: Paginated<NotFoundPath>; retentionDays: number }>();

const { t, locale } = useI18n();

const columns = computed<TableColumn<NotFoundPath>[]>(() => [
    { accessorKey: 'path', header: t('Path') },
    { accessorKey: 'hits', header: t('Count') },
    { accessorKey: 'updated_at', header: t('Last seen') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);

const when = (value: string) => new Date(value).toLocaleString(locale.value);

function dismiss(id: number) {
    router.delete(`/admin/not-found/${id}`, { preserveScroll: true });
}
</script>

<template>
    <PageMeta :title="t('404 log')" />
    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Addresses on the site that answered “not found”, with how often. Only the path is kept, never who asked; bots are left out, and paths not seen for :days days are removed.',
                { days: String(retentionDays) },
            )
        }}
    </p>

    <UTable
        :data="paths.data"
        :columns="columns"
        :empty="t('No 404s recorded.')"
        class="rounded-lg border border-default"
    >
        <template #path-cell="{ row }">
            <span class="font-mono text-xs break-all">{{ row.original.path }}</span>
        </template>
        <template #updated_at-cell="{ row }">
            <span class="whitespace-nowrap text-muted">{{ when(row.original.updated_at) }}</span>
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    :label="t('Create redirect')"
                    icon="i-lucide-corner-up-right"
                    size="sm"
                    variant="outline"
                    :to="`/admin/redirects/create?from=${encodeURIComponent(row.original.path)}`"
                />
                <UButton
                    icon="i-lucide-x"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Dismiss')"
                    @click="dismiss(row.original.id)"
                />
            </div>
        </template>
    </UTable>

    <div v-if="paths.last_page > 1" class="mt-4 flex justify-center">
        <UPagination
            :page="paths.current_page"
            :total="paths.total"
            :items-per-page="50"
            :to="(page: number) => `/admin/not-found?page=${page}`"
        />
    </div>
</template>
