<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import type { CspReport, Paginated } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

defineProps<{ reports: Paginated<CspReport>; retentionDays: number }>();

const { t, locale } = useI18n();

const columns = computed<TableColumn<CspReport>[]>(() => [
    { accessorKey: 'directive', header: t('Directive') },
    { accessorKey: 'blocked', header: t('Blocked') },
    { accessorKey: 'document_path', header: t('Page') },
    { accessorKey: 'count', header: t('Count') },
    { accessorKey: 'created_at', header: t('First seen') },
    { accessorKey: 'updated_at', header: t('Last seen') },
]);

const when = (value: string) => new Date(value).toLocaleString(locale.value);
</script>

<template>
    <PageMeta :title="t('CSP reports')" />
    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Browsers report what the Content-Security-Policy blocked. Only the directive, the origin of what was blocked and the page path are kept, never visitor addresses. Reports not seen for :days days are removed.',
                { days: String(retentionDays) },
            )
        }}
    </p>

    <UTable
        :data="reports.data"
        :columns="columns"
        :empty="t('No violations reported.')"
        class="rounded-lg border border-default"
    >
        <template #directive-cell="{ row }">
            <span class="font-mono text-xs">{{ row.original.directive }}</span>
        </template>
        <template #blocked-cell="{ row }">
            <span class="font-mono text-xs break-all">{{ row.original.blocked || '—' }}</span>
        </template>
        <template #document_path-cell="{ row }">
            <span class="font-mono text-xs break-all">{{ row.original.document_path }}</span>
        </template>
        <template #created_at-cell="{ row }">
            <span class="whitespace-nowrap text-muted">{{ when(row.original.created_at) }}</span>
        </template>
        <template #updated_at-cell="{ row }">
            <span class="whitespace-nowrap text-muted">{{ when(row.original.updated_at) }}</span>
        </template>
    </UTable>

    <div v-if="reports.last_page > 1" class="mt-4 flex justify-center">
        <UPagination
            :page="reports.current_page"
            :total="reports.total"
            :items-per-page="50"
            :to="(page: number) => `/admin/csp-reports?page=${page}`"
        />
    </div>
</template>
