<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import type { RateLimit } from '@/shared/types';

defineProps<{ rateLimits: RateLimit[] }>();

const { t } = useI18n();

const columns = computed<TableColumn<RateLimit>[]>(() => [
    { accessorKey: 'path', header: t('Address') },
    { accessorKey: 'method', header: t('Requests') },
    { accessorKey: 'max_requests', header: t('Limit per visitor') },
    { id: 'actions', header: '', meta: { class: { td: 'text-right' } } },
]);

const methods = computed<Record<string, string>>(() => ({
    any: t('All'),
    get: t('Reading (GET)'),
    post: t('Sending (POST)'),
}));

function limit(rule: RateLimit): string {
    const count = rule.max_requests.toLocaleString();
    if (rule.per === 'hour') return t(':count an hour', { count });
    if (rule.per === 'day') return t(':count a day', { count });
    return t(':count a minute', { count });
}
</script>

<template>
    <PageMeta :title="t('Rate limits')" />
    <PageActions>
        <UButton :label="t('New rate limit')" icon="i-lucide-plus" to="/admin/rate-limits/create" />
    </PageActions>

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{
            t(
                'How often each visitor may ask for an address. A visitor over the limit gets “Too many requests” until it frees up. These come on top of the limits built into sign-in, forms and the API.',
            )
        }}
    </p>

    <UTable :data="rateLimits" :columns="columns" class="rounded-lg border border-default">
        <template #path-cell="{ row }">
            <p class="font-mono text-xs break-all text-highlighted">{{ row.original.path }}</p>
            <p v-if="row.original.note" class="text-xs text-muted">{{ row.original.note }}</p>
        </template>
        <template #method-cell="{ row }">
            {{ methods[row.original.method] ?? row.original.method }}
        </template>
        <template #max_requests-cell="{ row }">{{ limit(row.original) }}</template>
        <template #actions-cell="{ row }">
            <div class="flex justify-end gap-1">
                <UButton
                    icon="i-lucide-pencil"
                    color="neutral"
                    variant="ghost"
                    size="sm"
                    :aria-label="t('Edit')"
                    :to="`/admin/rate-limits/${row.original.id}/edit`"
                />
                <ConfirmDelete
                    :url="`/admin/rate-limits/${row.original.id}`"
                    :title="t('Remove the rate limit on :path?', { path: row.original.path })"
                    :description="t('Visitors will only meet the limits built in.')"
                />
            </div>
        </template>
        <template #empty>
            <div class="space-y-3 py-6 text-center text-sm text-muted">
                <p>{{ t('No rate limits yet.') }}</p>
                <UButton
                    :label="t('Limit the contact form')"
                    icon="i-lucide-plus"
                    color="neutral"
                    variant="outline"
                    to="/admin/rate-limits/create?path=/contact"
                />
            </div>
        </template>
    </UTable>
</template>
