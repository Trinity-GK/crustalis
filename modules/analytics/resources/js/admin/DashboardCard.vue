<script setup lang="ts">
import { computed } from 'vue';
import type { AnalyticsSlowPage, AnalyticsSummary } from '@/shared/types';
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

const regions = computed(() => {
    try {
        return new Intl.DisplayNames([locale.value], { type: 'region' });
    } catch {
        return null;
    }
});

function country(code: string): string {
    return regions.value?.of(code) ?? code;
}

function share(visitors: number): string {
    const all = props.data.last30.visitors;
    return all === 0
        ? '–'
        : (visitors / all).toLocaleString(locale.value, { style: 'percent', maximumFractionDigits: 1 });
}

// Google's limits: good up to the first, poor from the second.
const limits = { lcp: [2500, 4000], inp: [200, 500], cls: [0.1, 0.25] } as const;

function rating(metric: keyof typeof limits, value: number | null): 'success' | 'warning' | 'error' | 'neutral' {
    if (value === null) {
        return 'neutral';
    }
    const [good, poor] = limits[metric];
    return value <= good ? 'success' : value <= poor ? 'warning' : 'error';
}

function shown(metric: keyof typeof limits, value: number | null): string {
    if (value === null) {
        return '–';
    }
    if (metric === 'cls') {
        return value.toLocaleString(locale.value, { maximumFractionDigits: 2 });
    }
    if (metric === 'lcp') {
        return t(':seconds s', { seconds: (value / 1000).toLocaleString(locale.value, { maximumFractionDigits: 1 }) });
    }
    return t(':ms ms', { ms: Math.round(value).toLocaleString(locale.value) });
}

const vitals = computed(() =>
    props.data.slowPages.map((page: AnalyticsSlowPage) => ({
        page,
        cells: (['lcp', 'inp', 'cls'] as const).map((metric) => ({
            metric,
            text: shown(metric, page[metric]),
            color: rating(metric, page[metric]),
        })),
    })),
);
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
        <div class="mt-6 grid gap-6 lg:grid-cols-2">
            <div>
                <p class="mb-2 text-sm font-medium text-highlighted">{{ t('Countries (30 days)') }}</p>
                <ul v-if="data.countries.length" class="divide-y divide-default text-sm">
                    <li
                        v-for="row in data.countries"
                        :key="row.country"
                        class="flex items-center justify-between gap-4 py-1.5"
                    >
                        <span class="min-w-0 truncate">{{ country(row.country) }}</span>
                        <span class="shrink-0 text-muted tabular-nums">{{ row.views.toLocaleString(locale) }}</span>
                    </li>
                </ul>
                <p v-else class="text-sm text-muted">{{ t('Nothing yet.') }}</p>
                <p v-if="data.countrySource === 'db-ip'" class="mt-2 text-xs text-muted">
                    <a href="https://db-ip.com" target="_blank" rel="noopener" class="underline">{{
                        t('IP geolocation by DB-IP')
                    }}</a>
                </p>
                <p v-else-if="data.countrySource === 'max-mind'" class="mt-2 text-xs text-muted">
                    {{ t('This product includes GeoLite2 data created by MaxMind.') }}
                </p>
            </div>
            <div>
                <p class="mb-2 text-sm font-medium text-highlighted">{{ t('Campaigns (30 days)') }}</p>
                <ul v-if="data.campaigns.length" class="divide-y divide-default text-sm">
                    <li
                        v-for="row in data.campaigns"
                        :key="`${row.source}|${row.medium}|${row.campaign}`"
                        class="flex items-center justify-between gap-4 py-1.5"
                    >
                        <span class="min-w-0 truncate">
                            {{ row.campaign || row.source || t('(no name)') }}
                            <span class="text-muted">{{ [row.source, row.medium].filter(Boolean).join(' / ') }}</span>
                        </span>
                        <span class="shrink-0 text-muted tabular-nums">{{ row.views.toLocaleString(locale) }}</span>
                    </li>
                </ul>
                <p v-else class="text-sm text-muted">
                    {{ t('Links with utm_source, utm_medium or utm_campaign show here.') }}
                </p>
            </div>
        </div>
        <div v-if="data.goals.length" class="mt-6">
            <p class="mb-2 text-sm font-medium text-highlighted">{{ t('Goals (30 days)') }}</p>
            <ul class="divide-y divide-default text-sm">
                <li v-for="goal in data.goals" :key="goal.id" class="flex items-center justify-between gap-4 py-1.5">
                    <span class="min-w-0 truncate">{{ goal.name }}</span>
                    <span class="shrink-0 text-muted tabular-nums">
                        {{
                            t(':visitors visitors, :share', {
                                visitors: goal.visitors.toLocaleString(locale),
                                share: share(goal.visitors),
                            })
                        }}
                    </span>
                </li>
            </ul>
        </div>
        <div class="mt-6">
            <p class="text-sm font-medium text-highlighted">{{ t('Slowest pages (30 days)') }}</p>
            <p class="mb-2 text-xs text-muted">
                {{ t('Measured in visitors’ browsers: 3 in 4 visits were this fast or faster.') }}
            </p>
            <table v-if="vitals.length" class="w-full text-sm">
                <thead class="text-left text-xs text-muted">
                    <tr>
                        <th class="py-1 font-normal">{{ t('Page') }}</th>
                        <th class="px-2 py-1 font-normal" :title="t('Largest content shown')">LCP</th>
                        <th class="px-2 py-1 font-normal" :title="t('Answer to clicks and keys')">INP</th>
                        <th class="px-2 py-1 font-normal" :title="t('Layout shift')">CLS</th>
                    </tr>
                </thead>
                <tbody class="divide-y divide-default">
                    <tr v-for="row in vitals" :key="row.page.path">
                        <td class="max-w-0 truncate py-1.5">{{ row.page.path }}</td>
                        <td v-for="cell in row.cells" :key="cell.metric" class="px-2 py-1.5">
                            <UBadge :label="cell.text" :color="cell.color" variant="subtle" size="sm" />
                        </td>
                    </tr>
                </tbody>
            </table>
            <p v-else class="text-sm text-muted">{{ t('Nothing yet.') }}</p>
        </div>
    </UCard>
</template>
