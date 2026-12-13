<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import ListPagination from '@/admin/components/ListPagination.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { NewsletterCampaign, Paginated } from '@/shared/types';

defineProps<{ campaigns: Paginated<NewsletterCampaign> }>();

const { t } = useI18n();

const columns = computed<TableColumn<NewsletterCampaign>[]>(() => [
    { accessorKey: 'subject', header: t('Subject') },
    { accessorKey: 'locale', header: t('Language') },
    { accessorKey: 'status', header: t('Status') },
    { id: 'when', header: t('When') },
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

const statusColor = (value: string) =>
    ({ scheduled: 'info', sending: 'primary', paused: 'warning', sent: 'success', cancelled: 'neutral' } as const)[
        value as 'sent'
    ] ?? 'neutral';

// The date that matters for each state: when it will go, when it went, or when it was last touched.
function when(campaign: NewsletterCampaign): string {
    if (campaign.status === 'scheduled' && campaign.scheduled_at) return campaign.scheduled_at;
    return campaign.finished_at ?? campaign.started_at ?? campaign.updated_at;
}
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
        <template #empty>
            <div class="space-y-3 py-6 text-center text-sm text-muted">
                <p>{{ t('No campaigns yet.') }}</p>
                <UButton
                    :label="t('Write the first one')"
                    icon="i-lucide-plus"
                    color="neutral"
                    variant="outline"
                    :to="route('newsletter.admin.campaigns.create')"
                />
            </div>
        </template>
        <template #subject-cell="{ row }">
            <ULink :to="route('newsletter.admin.campaigns.show', { campaign: row.original.id })" class="font-medium">
                {{ row.original.subject }}
            </ULink>
        </template>
        <template #locale-cell="{ row }">{{ row.original.locale ?? t('All languages') }}</template>
        <template #status-cell="{ row }">
            <UBadge
                :label="statusLabel(row.original.status)"
                :color="statusColor(row.original.status)"
                :variant="row.original.status === 'draft' ? 'outline' : 'subtle'"
            />
        </template>
        <template #when-cell="{ row }">
            <LocalTime :value="when(row.original)" :options="{ dateStyle: 'medium', timeStyle: 'short' }" />
        </template>
        <template #counts-cell="{ row }">
            <span class="tabular-nums">
                {{ row.original.sent_count }} / {{ row.original.bounced_count }} / {{ row.original.unsubscribed_count }}
            </span>
        </template>
    </UTable>
    <ListPagination :list="campaigns" :per-page="20" />
</template>
