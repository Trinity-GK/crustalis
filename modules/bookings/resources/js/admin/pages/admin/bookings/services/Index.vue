<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';

// Server side: modules/bookings/src/admin/services.rs.
type Row = { id: number; name: string; slug: string; minutes: number; active: boolean; needsConfirmation: boolean };
defineProps<{ services: Row[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<Row>[]>(() => [
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'minutes', header: t('Length') },
    { accessorKey: 'active', header: t('Status') },
    { id: 'actions', header: '' },
]);
</script>

<template>
    <PageMeta :title="t('Services')" />

    <div class="mb-4 flex flex-wrap items-center justify-between gap-2">
        <p class="max-w-3xl text-sm text-muted">{{ t('What people can book, each with its own times.') }}</p>
        <div class="flex gap-2">
            <UButton :label="t('Bookings')" color="neutral" variant="outline" to="/admin/bookings" />
            <UButton :label="t('Add service')" icon="i-lucide-plus" to="/admin/bookings/services/create" />
        </div>
    </div>

    <UTable :data="services" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('Nothing to book yet.') }}</template>
        <template #name-cell="{ row }">
            <ULink :to="`/admin/bookings/services/${row.original.id}/edit`" class="font-medium">{{
                row.original.name
            }}</ULink>
            <span class="block text-xs text-muted">/bookings/{{ row.original.slug }}</span>
        </template>
        <template #minutes-cell="{ row }">{{ t(':count minutes', { count: String(row.original.minutes) }) }}</template>
        <template #active-cell="{ row }">
            <UBadge v-if="!row.original.active" color="neutral" variant="subtle">{{ t('Off') }}</UBadge>
            <UBadge v-else-if="row.original.needsConfirmation" color="warning" variant="subtle">{{
                t('Staff confirm')
            }}</UBadge>
            <UBadge v-else color="success" variant="subtle">{{ t('Open') }}</UBadge>
        </template>
        <template #actions-cell="{ row }">
            <ConfirmDelete
                :url="`/admin/bookings/services/${row.original.id}`"
                :title="t('Remove :name?', { name: row.original.name })"
                :description="
                    t(
                        `Its bookings are removed too, without emails. To stop new bookings and keep these, switch it off instead. This can’t be undone.`,
                    )
                "
            />
        </template>
    </UTable>
</template>
