<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { QrCodeRow } from '@/shared/types';

// Server side: modules/qr_codes/src/admin.rs. Codes are made in each page's editor; this lists them
// all, for staff with qr_codes.manage.
defineProps<{ codes: QrCodeRow[] }>();

const { t } = useI18n();

function editor(code: QrCodeRow): string {
    return code.contentType === 'page'
        ? route('pages.admin.pages.edit', { page: code.pageId })
        : route('pages.admin.entries.edit', { content_type: code.contentType, page: code.pageId });
}

const columns = computed<TableColumn<QrCodeRow>[]>(() => [
    { accessorKey: 'shortUrl', header: t('Address') },
    { accessorKey: 'pageTitle', header: t('Page') },
    { accessorKey: 'campaign', header: t('Campaign') },
    { accessorKey: 'createdAt', header: t('Made') },
    { id: 'actions', header: '' },
]);
</script>

<template>
    <PageMeta :title="t('QR codes')" />

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'Each code leads to its page even after the page’s address changes, and visits through it count as their own campaign in analytics. Make and download codes in a page’s editor.',
            )
        }}
    </p>

    <UTable :data="codes" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No QR codes yet.') }}</template>
        <template #shortUrl-cell="{ row }">
            <span class="font-medium break-all">{{ row.original.shortUrl }}</span>
        </template>
        <template #pageTitle-cell="{ row }">
            <ULink v-if="row.original.contentType" :to="editor(row.original)">{{ row.original.pageTitle }}</ULink>
            <span v-else class="text-muted">{{ t('A removed page') }}</span>
        </template>
        <template #createdAt-cell="{ row }">
            <LocalTime :value="row.original.createdAt" />
        </template>
        <template #actions-cell="{ row }">
            <ConfirmDelete
                :url="route('qr_codes.admin.destroy', { code: row.original.id })"
                :title="t('Remove the code :code?', { code: row.original.code })"
                :description="t(`Printed copies of it will lead nowhere. This can’t be undone.`)"
            />
        </template>
    </UTable>
</template>
