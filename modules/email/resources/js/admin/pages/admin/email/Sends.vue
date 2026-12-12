<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { formatDate, useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { EmailSendRow, Paginated } from '@/shared/types';

// Server side: modules/email/src/admin/sends.rs. The log names templates and accounts, never addresses.
const props = defineProps<{
    sends: Paginated<EmailSendRow>;
    sources: string[];
    week: { sent: number; bounced: number; complained: number };
    filters: { source: string; status: string; from: string; until: string };
}>();

const { t, locale } = useI18n();

// Select options can't have an empty value, so "any" is `all` here and no filter on the server.
const source = ref(props.filters.source || 'all');
const status = ref(props.filters.status || 'all');
const from = ref(props.filters.from);
const until = ref(props.filters.until);

const statusLabels = computed<Record<string, string>>(() => ({
    queued: t('Queued'),
    sent: t('Sent'),
    failed: t('Failed'),
    suppressed: t('Suppressed'),
    bounced: t('Bounced'),
    soft_bounced: t('Soft bounce'),
    complained: t('Marked as spam'),
}));
const statuses = computed(() => [
    { label: t('Any status'), value: 'all' },
    ...Object.entries(statusLabels.value).map(([value, label]) => ({ label, value })),
]);
const sourceItems = computed(() => [
    { label: t('Any source'), value: 'all' },
    ...props.sources.map((value) => ({ label: value, value })),
]);

const rate = (count: number): string =>
    props.week.sent > 0 ? `${((count / props.week.sent) * 100).toFixed(1)}%` : '0%';

function query(): Record<string, string> {
    const filters: Record<string, string> = {};
    if (source.value !== 'all') filters.source = source.value;
    if (status.value !== 'all') filters.status = status.value;
    if (from.value) filters.from = from.value;
    if (until.value) filters.until = until.value;
    return filters;
}

function filter(): void {
    router.get(route('email.admin.sends.index'), query(), { preserveState: true, preserveScroll: true });
}

function pageUrl(page: number): string {
    return `${route('email.admin.sends.index')}?${new URLSearchParams({ ...query(), page: String(page) })}`;
}

const columns = computed<TableColumn<EmailSendRow>[]>(() => [
    { accessorKey: 'createdAt', header: t('Date') },
    { accessorKey: 'template', header: t('Template') },
    { accessorKey: 'recipient', header: t('Recipient') },
    { accessorKey: 'source', header: t('Source') },
    { accessorKey: 'status', header: t('Status') },
]);

const color = (value: string): 'success' | 'error' | 'warning' | 'neutral' =>
    value === 'sent'
        ? 'success'
        : ['failed', 'bounced', 'complained'].includes(value)
          ? 'error'
          : ['suppressed', 'soft_bounced'].includes(value)
            ? 'warning'
            : 'neutral';
</script>

<template>
    <PageMeta :title="t('Sending log')" />

    <div class="mb-6 grid max-w-3xl gap-4 sm:grid-cols-3">
        <UCard>
            <p class="text-sm text-muted">{{ t('Sent in the last 7 days') }}</p>
            <p class="text-2xl font-semibold">{{ week.sent }}</p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Bounced') }}</p>
            <p class="text-2xl font-semibold">{{ rate(week.bounced) }}</p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Marked as spam') }}</p>
            <p class="text-2xl font-semibold">{{ rate(week.complained) }}</p>
        </UCard>
    </div>

    <div class="mb-4 flex flex-wrap items-end gap-2">
        <USelect v-model="source" :items="sourceItems" class="w-48" @update:model-value="filter" />
        <USelect v-model="status" :items="statuses" class="w-48" @update:model-value="filter" />
        <UFormField :label="t('From')">
            <UInput v-model="from" type="date" @change="filter" />
        </UFormField>
        <UFormField :label="t('Until')">
            <UInput v-model="until" type="date" @change="filter" />
        </UFormField>
    </div>

    <UTable :data="sends.data" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('Nothing sent yet.') }}</template>
        <template #createdAt-cell="{ row }">
            <span class="whitespace-nowrap text-muted">
                {{ formatDate(row.original.createdAt, locale, { dateStyle: 'medium', timeStyle: 'short' }) }}
            </span>
        </template>
        <template #template-cell="{ row }">{{ row.original.template ?? '—' }}</template>
        <template #recipient-cell="{ row }">{{ row.original.recipient ?? '—' }}</template>
        <template #source-cell="{ row }"><code>{{ row.original.source }}</code></template>
        <template #status-cell="{ row }">
            <UBadge
                :color="color(row.original.status)"
                variant="subtle"
                :label="statusLabels[row.original.status] ?? row.original.status"
            />
            <p v-if="row.original.error" class="mt-1 max-w-md text-xs text-muted">{{ row.original.error }}</p>
        </template>
    </UTable>

    <div v-if="sends.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="sends.current_page" :total="sends.total" :items-per-page="50" :to="pageUrl" />
    </div>
</template>
