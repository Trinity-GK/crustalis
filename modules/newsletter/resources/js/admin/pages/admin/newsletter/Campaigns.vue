<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ListPagination from '@/admin/components/ListPagination.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NewsletterCampaign, Paginated } from '@/shared/types';

defineProps<{ campaigns: Paginated<NewsletterCampaign> }>();

const { t } = useI18n();

const columns = computed<TableColumn<NewsletterCampaign>[]>(() => [
    { accessorKey: 'subject', header: t('Subject') },
    { accessorKey: 'locale', header: t('Language') },
    { accessorKey: 'status', header: t('Status') },
    { id: 'counts', header: t('Sent / bounced / unsubscribed') },
]);

const statusLabel = (value: string): string =>
    ({
        draft: t('Draft'),
        scheduled: t('Scheduled'),
        sending: t('Sending'),
        paused: t('Paused'),
        sent: t('Sent'),
        cancelled: t('Cancelled'),
    })[value] ?? value;
</script>

<template>
    <PageMeta :title="t('Campaigns')" />
    <PageActions>
        <UButton
            :label="t('Subscribers')"
            icon="i-lucide-users"
            color="neutral"
            variant="outline"
            :to="route('newsletter.admin.subscribers.index')"
        />
        <UButton :label="t('New campaign')" icon="i-lucide-plus" :to="route('newsletter.admin.campaigns.create')" />
    </PageActions>

    <UTable :data="campaigns.data" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No campaigns yet.') }}</template>
        <template #subject-cell="{ row }">
            <ULink :to="route('newsletter.admin.campaigns.show', { campaign: row.original.id })" class="font-medium">
                {{ row.original.subject }}
            </ULink>
        </template>
        <template #locale-cell="{ row }">{{ row.original.locale ?? t('All languages') }}</template>
        <template #status-cell="{ row }">{{ statusLabel(row.original.status) }}</template>
        <template #counts-cell="{ row }">
            <span class="tabular-nums">
                {{ row.original.sent_count }} / {{ row.original.bounced_count }} / {{ row.original.unsubscribed_count }}
            </span>
        </template>
    </UTable>
    <ListPagination :list="campaigns" :per-page="20" />
</template>
