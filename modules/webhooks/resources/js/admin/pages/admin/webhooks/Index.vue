<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Webhook } from '@/shared/types';

defineProps<{ webhooks: Webhook[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<Webhook>[]>(() => [
    { accessorKey: 'name', header: t('Name') },
    { accessorKey: 'last_status', header: t('Last delivery') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);

function succeeded(status: string | null): boolean {
    return status !== null && /^2\d\d$/.test(status);
}
</script>

<template>
    <PageMeta :title="t('Webhooks')" />
    <PageActions>
        <UButton :label="t('New webhook')" icon="i-lucide-plus" :to="route('webhooks.admin.webhooks.create')" />
    </PageActions>

    <p class="mb-4 max-w-2xl text-sm text-muted">
        {{
            t(
                'Webhooks tell other services when pages change: each change is sent as signed JSON to every active address.',
            )
        }}
    </p>

    <UTable :data="webhooks" :columns="columns" class="rounded-lg border border-default">
        <template #name-cell="{ row }">
            <div>
                <p class="font-medium text-highlighted">
                    {{ row.original.name }}
                    <UBadge
                        v-if="!row.original.active"
                        :label="t('Paused')"
                        size="sm"
                        variant="subtle"
                        color="neutral"
                    />
                </p>
                <p class="font-mono text-xs text-muted">{{ row.original.url }}</p>
            </div>
        </template>
        <template #last_status-cell="{ row }">
            <div v-if="row.original.last_status" class="flex items-center gap-2">
                <UBadge
                    :label="row.original.last_status"
                    :color="succeeded(row.original.last_status) ? 'success' : 'error'"
                    variant="subtle"
                    size="sm"
                />
                <span v-if="row.original.last_delivered_at" class="text-xs text-muted">
                    <LocalTime :value="row.original.last_delivered_at" />
                </span>
            </div>
            <span v-else class="text-xs text-muted">{{ t('Nothing sent yet') }}</span>
        </template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="route('webhooks.admin.webhooks.edit', { webhook: row.original.id })"
                />
                <ConfirmDelete
                    :url="route('webhooks.admin.webhooks.destroy', { webhook: row.original.id })"
                    :title="t('Remove the :name webhook?', { name: row.original.name })"
                    :description="t('This can\'t be undone.')"
                />
            </div>
        </template>
        <template #empty>
            <p class="py-6 text-center text-sm text-muted">{{ t('No webhooks yet.') }}</p>
        </template>
    </UTable>
</template>
