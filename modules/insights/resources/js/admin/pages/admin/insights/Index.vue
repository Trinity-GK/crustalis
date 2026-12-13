<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { router } from '@inertiajs/vue3';
import type { TableColumn } from '@nuxt/ui';
import { computed, ref } from 'vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { formatDate, useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type {
    InsightError,
    InsightLine,
    InsightPoint,
    InsightRange,
    InsightSummary,
    InsightTask,
} from '@/shared/types';

// Server side: modules/insights/src/admin.rs.
const props = defineProps<{
    range: InsightRange;
    summary: InsightSummary;
    chart: InsightPoint[];
    routes: InsightLine[];
    queries: InsightLine[];
    jobs: InsightLine[];
    tasks: InsightTask[];
    errors: InsightError[];
    slowRequestMs: number;
    slowQueryMs: number;
    keepDays: number;
}>();

const { t, locale } = useI18n();

const ranges = computed(() => [
    { value: '1h' as InsightRange, label: t('Last hour') },
    { value: '24h' as InsightRange, label: t('Last 24 hours') },
    { value: '7d' as InsightRange, label: t('Last 7 days') },
]);

function show(range: InsightRange): void {
    router.get(route('insights.admin.index'), { range }, { preserveScroll: true, preserveState: true });
}

const peak = computed(() => Math.max(1, ...props.chart.map((point) => point.count)));

function number(value: number): string {
    return new Intl.NumberFormat(locale.value).format(value);
}

function ms(value: number): string {
    return value >= 1000
        ? `${new Intl.NumberFormat(locale.value, { maximumFractionDigits: 1 }).format(value / 1000)} s`
        : `${number(value)} ms`;
}

function lineColumns(label: string, detail: string): TableColumn<InsightLine>[] {
    return [
        { accessorKey: 'label', header: label },
        { accessorKey: 'detail', header: detail },
        { accessorKey: 'count', header: t('Count') },
        { accessorKey: 'averageMs', header: t('Average') },
        { accessorKey: 'maxMs', header: t('Slowest') },
    ];
}

const taskColumns = computed<TableColumn<InsightTask>[]>(() => [
    { accessorKey: 'task', header: t('Task') },
    { accessorKey: 'lastStatus', header: t('Status') },
    { accessorKey: 'lastRunAt', header: t('Last run') },
    { accessorKey: 'lastDurationMs', header: t('Took') },
    { accessorKey: 'failures', header: t('Failures') },
]);

const resolving = ref<number | null>(null);

function resolve(error: InsightError): void {
    router.delete(route('insights.admin.resolve', { id: error.id }), {
        preserveScroll: true,
        onStart: () => (resolving.value = error.id),
        onFinish: () => (resolving.value = null),
    });
}
</script>

<template>
    <PageMeta :title="t('Insights')" />

    <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
        <p class="max-w-3xl text-sm text-muted">
            {{
                t(
                    'How the site has been running. Only route patterns, query text and error types are kept, never visitor addresses or what they sent. Counts are kept for :days days.',
                    { days: String(keepDays) },
                )
            }}
        </p>
        <div class="flex gap-1" role="group" :aria-label="t('Period')">
            <UButton
                v-for="option in ranges"
                :key="option.value"
                :label="option.label"
                size="sm"
                :color="option.value === range ? 'primary' : 'neutral'"
                :variant="option.value === range ? 'solid' : 'outline'"
                :aria-pressed="option.value === range"
                @click="show(option.value)"
            />
        </div>
    </div>

    <div class="mb-6 grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <UCard>
            <p class="text-sm text-muted">{{ t('Requests') }}</p>
            <p class="text-2xl font-semibold">{{ number(summary.requests) }}</p>
            <p class="text-xs text-muted">{{ t('Average :time', { time: ms(summary.averageMs) }) }}</p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Server errors') }}</p>
            <p class="text-2xl font-semibold" :class="summary.failed ? 'text-error' : ''">
                {{ number(summary.failed) }}
            </p>
            <p class="text-xs text-muted">
                {{ t(':count slower than :time', { count: number(summary.slow), time: ms(slowRequestMs) }) }}
            </p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Queued jobs') }}</p>
            <p class="text-2xl font-semibold">{{ number(summary.jobs) }}</p>
            <p class="text-xs text-muted">
                {{ t(':count failed', { count: number(summary.failedJobs) }) }}
                <template v-if="summary.pending !== null">
                    · {{ t(':count waiting', { count: number(summary.pending) }) }}
                </template>
            </p>
        </UCard>
        <UCard>
            <p class="text-sm text-muted">{{ t('Failed jobs to look at') }}</p>
            <p class="text-2xl font-semibold" :class="summary.failedTotal ? 'text-warning' : ''">
                {{ number(summary.failedTotal) }}
            </p>
            <ULink to="/admin/system" class="text-xs text-primary">{{ t('Open System') }}</ULink>
        </UCard>
    </div>

    <UCard class="mb-6">
        <template #header>
            <h2 class="font-medium">{{ t('Requests over time') }}</h2>
        </template>
        <div class="flex h-32 items-end gap-px" role="img" :aria-label="t('Requests over time')">
            <div
                v-for="point in chart"
                :key="point.at"
                class="flex flex-1 flex-col justify-end"
                :title="`${formatDate(new Date(point.at * 1000).toISOString(), locale, { dateStyle: 'short', timeStyle: 'short' })}: ${number(point.count)}`"
            >
                <div class="bg-error" :style="{ height: `${(point.failed / peak) * 100}%` }" />
                <div class="bg-primary/70" :style="{ height: `${((point.count - point.failed) / peak) * 100}%` }" />
            </div>
        </div>
    </UCard>

    <section class="mb-6">
        <h2 class="mb-2 font-medium">{{ t('Routes, by total time') }}</h2>
        <UTable
            :data="routes"
            :columns="lineColumns(t('Route'), t('Method'))"
            :empty="t('No requests counted yet.')"
            class="rounded-lg border border-default"
        >
            <template #label-cell="{ row }">
                <span class="font-mono text-xs break-all">{{ row.original.label }}</span>
            </template>
            <template #count-cell="{ row }">
                {{ number(row.original.count) }}
                <UBadge v-if="row.original.failed" color="error" variant="subtle" size="sm" class="ms-1">
                    {{ t(':count errors', { count: number(row.original.failed) }) }}
                </UBadge>
            </template>
            <template #averageMs-cell="{ row }">{{ ms(row.original.averageMs) }}</template>
            <template #maxMs-cell="{ row }">{{ ms(row.original.maxMs) }}</template>
        </UTable>
    </section>

    <section class="mb-6">
        <h2 class="mb-2 font-medium">{{ t('Slow queries') }}</h2>
        <p class="mb-2 text-sm text-muted">
            {{ t('Queries that took at least :time. Values are never kept.', { time: ms(slowQueryMs) }) }}
        </p>
        <UTable
            :data="queries"
            :columns="lineColumns(t('Query'), t('Where'))"
            :empty="t('No slow queries.')"
            class="rounded-lg border border-default"
        >
            <template #label-cell="{ row }">
                <code class="block max-w-xl text-xs break-all whitespace-pre-wrap">{{ row.original.label }}</code>
            </template>
            <template #detail-cell="{ row }">
                <span class="font-mono text-xs break-all">{{ row.original.detail }}</span>
            </template>
            <template #count-cell="{ row }">{{ number(row.original.count) }}</template>
            <template #averageMs-cell="{ row }">{{ ms(row.original.averageMs) }}</template>
            <template #maxMs-cell="{ row }">{{ ms(row.original.maxMs) }}</template>
        </UTable>
    </section>

    <section class="mb-6">
        <h2 class="mb-2 font-medium">{{ t('Queued jobs') }}</h2>
        <UTable
            :data="jobs"
            :columns="lineColumns(t('Job'), t('Queue'))"
            :empty="t('No jobs ran.')"
            class="rounded-lg border border-default"
        >
            <template #label-cell="{ row }">
                <span class="font-mono text-xs break-all">{{ row.original.label }}</span>
            </template>
            <template #count-cell="{ row }">
                {{ number(row.original.count) }}
                <UBadge v-if="row.original.failed" color="error" variant="subtle" size="sm" class="ms-1">
                    {{ t(':count failed', { count: number(row.original.failed) }) }}
                </UBadge>
            </template>
            <template #averageMs-cell="{ row }">{{ ms(row.original.averageMs) }}</template>
            <template #maxMs-cell="{ row }">{{ ms(row.original.maxMs) }}</template>
        </UTable>
    </section>

    <section class="mb-6">
        <h2 class="mb-2 font-medium">{{ t('Scheduled tasks') }}</h2>
        <UTable
            :data="tasks"
            :columns="taskColumns"
            :empty="t('No scheduled task has run yet. Is the scheduler running?')"
            class="rounded-lg border border-default"
        >
            <template #task-cell="{ row }">
                <span class="font-mono text-xs break-all">{{ row.original.task }}</span>
                <p v-if="row.original.lastError" class="mt-1 text-xs text-error">{{ row.original.lastError }}</p>
            </template>
            <template #lastStatus-cell="{ row }">
                <UBadge
                    :color="
                        row.original.lastStatus === 'failed'
                            ? 'error'
                            : row.original.lastStatus === 'ok'
                              ? 'success'
                              : 'neutral'
                    "
                    variant="subtle"
                >
                    {{
                        row.original.lastStatus === 'failed'
                            ? t('Failed')
                            : row.original.lastStatus === 'ok'
                              ? t('OK')
                              : t('Skipped')
                    }}
                </UBadge>
            </template>
            <template #lastRunAt-cell="{ row }">
                <LocalTime
                    v-if="row.original.lastRunAt"
                    :value="row.original.lastRunAt"
                    class="whitespace-nowrap text-muted"
                />
            </template>
            <template #lastDurationMs-cell="{ row }">{{ ms(row.original.lastDurationMs) }}</template>
            <template #failures-cell="{ row }">
                {{
                    t(':failures of :runs', {
                        failures: number(row.original.failures),
                        runs: number(row.original.runs),
                    })
                }}
            </template>
        </UTable>
    </section>

    <section>
        <h2 class="mb-2 font-medium">{{ t('Errors') }}</h2>
        <p class="mb-2 text-sm text-muted">
            {{ t('Server errors grouped by type and place. Resolving one hides it until it happens again.') }}
        </p>
        <p v-if="errors.length === 0" class="rounded-lg border border-default p-4 text-sm text-muted">
            {{ t('No errors. Good.') }}
        </p>
        <ul v-else class="divide-y divide-default rounded-lg border border-default">
            <li v-for="error in errors" :key="error.id" class="flex items-start justify-between gap-3 p-3">
                <div class="min-w-0">
                    <p class="font-mono text-xs break-all text-highlighted">{{ error.kind }}</p>
                    <p class="mt-1 text-sm break-words">{{ error.message }}</p>
                    <p class="mt-1 text-xs text-muted">
                        <span v-if="error.location" class="font-mono">{{ error.location }}</span>
                        · {{ t(':count times', { count: number(error.count) }) }} · {{ t('last') }}
                        <LocalTime :value="error.updatedAt" />
                    </p>
                </div>
                <UButton
                    :label="t('Resolve')"
                    size="sm"
                    color="neutral"
                    variant="outline"
                    :loading="resolving === error.id"
                    @click="resolve(error)"
                />
            </li>
        </ul>
    </section>
</template>
