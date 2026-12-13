<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import type { SmsMessage } from '@/shared/types';

// Server side: modules/sms/src/admin/messages.rs. The limit is under Admin → Settings → Sms.
const props = defineProps<{ sent: number; limit: number; provider: string; messages: SmsMessage[] }>();

const { t } = useI18n();

const used = computed(() => (props.limit > 0 ? Math.min(100, Math.round((props.sent / props.limit) * 100)) : 100));
const providerName = computed(
    () =>
        ({ laravel: t('The framework’s sender (Telnyx, or the log)'), twilio: 'Twilio', vonage: 'Vonage' })[
            props.provider
        ],
);
const purposes = computed<Record<string, string>>(() => ({
    'sms.check': t('Phone number check'),
    'sms.notice': t('Notice'),
    'bookings.reminder': t('Booking reminder'),
}));

const columns = computed<TableColumn<SmsMessage>[]>(() => [
    { accessorKey: 'created_at', header: t('When') },
    { accessorKey: 'purpose', header: t('For') },
    { accessorKey: 'ending', header: t('To') },
    { accessorKey: 'status', header: t('Status') },
]);
</script>

<template>
    <PageMeta :title="t('Text messages')" />

    <UCard class="mb-6 max-w-2xl">
        <p class="mb-2 font-medium">
            {{ t(':sent of :limit texts sent this month', { sent: String(sent), limit: String(limit) }) }}
        </p>
        <UProgress :model-value="used" :color="sent >= limit ? 'error' : 'primary'" />
        <p class="mt-3 text-sm text-muted">
            {{ t('Months are counted in UTC. Texts past the limit are held back, and admins hear about the first.') }}
            {{ t('Sent through: :provider.', { provider: providerName ?? provider }) }}
        </p>
        <UButton
            class="mt-3"
            :label="t('Change the limit')"
            color="neutral"
            variant="outline"
            size="sm"
            to="/admin/settings/modules/sms"
        />
    </UCard>

    <UTable :data="messages" :columns="columns" class="rounded-lg border border-default">
        <template #empty>{{ t('No texts this month.') }}</template>
        <template #created_at-cell="{ row }"><LocalTime :value="row.original.created_at" /></template>
        <template #purpose-cell="{ row }">{{ purposes[row.original.purpose] ?? row.original.purpose }}</template>
        <template #ending-cell="{ row }"><span class="font-mono">••• {{ row.original.ending }}</span></template>
        <template #status-cell="{ row }">
            <UBadge v-if="row.original.status === 'sent'" color="success" variant="subtle">{{ t('Sent') }}</UBadge>
            <UBadge v-else color="error" variant="subtle">{{ t('Held back') }}</UBadge>
        </template>
    </UTable>
</template>
