<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';

// On the overview for staff with `email.manage`, once the site has sent email this week.
const props = defineProps<{ data: { sent: number; bounced: number; complained: number } }>();

const { t } = useI18n();

const bounceRate = computed(() => (props.data.sent > 0 ? (props.data.bounced / props.data.sent) * 100 : 0));
// The rates mail providers start to act on.
const worrying = computed(() => bounceRate.value >= 5 || props.data.complained / props.data.sent >= 0.003);
</script>

<template>
    <UAlert
        :color="worrying ? 'warning' : 'neutral'"
        variant="subtle"
        icon="i-lucide-mail"
        :title="
            t(':count emails sent in the last 7 days, :rate bounced', {
                count: String(data.sent),
                rate: `${bounceRate.toFixed(1)}%`,
            })
        "
        :actions="[{ label: t('Sending log'), to: '/admin/email/sends', color: 'neutral', variant: 'outline' }]"
    />
</template>
