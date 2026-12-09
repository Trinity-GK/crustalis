<script setup lang="ts">
import { computed } from 'vue';
import type { AnalyticsSummary } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

// The overview's "Site visits" card, for staff with `analytics.view` while counting is on.
const props = defineProps<{ data: AnalyticsSummary }>();

const { t, locale } = useI18n();

const periods = computed(() => [
    { label: t('Views, 7 days'), value: props.data.last7.views },
    { label: t('Visitors, 7 days'), value: props.data.last7.visitors },
    { label: t('Views, 30 days'), value: props.data.last30.views },
    { label: t('Visitors, 30 days'), value: props.data.last30.visitors },
]);
</script>

<template>
    <UCard>
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Site visits') }}</p>
            <p class="text-xs text-muted">
                {{ t('Counted without cookies or personal data. Visitors are counted once a day.') }}
            </p>
        </template>
        <div class="grid gap-4 sm:grid-cols-4">
            <div v-for="period in periods" :key="period.label">
                <p class="text-sm text-muted">{{ period.label }}</p>
                <p class="text-2xl font-semibold text-highlighted">{{ period.value.toLocaleString(locale) }}</p>
            </div>
        </div>
        <div class="mt-6 grid gap-6 lg:grid-cols-2">
            <div>
                <p class="mb-2 text-sm font-medium text-highlighted">{{ t('Top pages (30 days)') }}</p>
                <ul v-if="data.topPages.length" class="divide-y divide-default text-sm">
                    <li
                        v-for="page in data.topPages"
                        :key="page.path"
                        class="flex items-center justify-between gap-4 py-1.5"
                    >
                        <span class="min-w-0 truncate">{{ page.path }}</span>
                        <span class="shrink-0 text-muted tabular-nums">{{ page.views.toLocaleString(locale) }}</span>
                    </li>
                </ul>
                <p v-else class="text-sm text-muted">{{ t('Nothing yet.') }}</p>
            </div>
            <div>
                <p class="mb-2 text-sm font-medium text-highlighted">{{ t('Top referrers (30 days)') }}</p>
                <ul v-if="data.topReferrers.length" class="divide-y divide-default text-sm">
                    <li
                        v-for="referrer in data.topReferrers"
                        :key="referrer.host"
                        class="flex items-center justify-between gap-4 py-1.5"
                    >
                        <span class="min-w-0 truncate">{{ referrer.host }}</span>
                        <span class="shrink-0 text-muted tabular-nums">{{
                            referrer.views.toLocaleString(locale)
                        }}</span>
                    </li>
                </ul>
                <p v-else class="text-sm text-muted">{{ t('Nothing yet.') }}</p>
            </div>
        </div>
    </UCard>
</template>
