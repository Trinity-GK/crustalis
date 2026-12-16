<script setup lang="ts">
import type { TableColumn } from '@nuxt/ui';
import { router } from '@inertiajs/vue3';
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import type { ClickTopElement, ClickVisitor } from '@/shared/types';

// Server side: modules/clicks/src/admin.rs.
const props = defineProps<{
    day: string;
    days: string[];
    visitors: ClickVisitor[];
    total: number;
    currentPage: number;
    perPage: number;
    views: number;
    clicks: number;
    topElements: ClickTopElement[];
    retentionDays: number;
}>();

const { t, locale } = useI18n();

const dayLabel = (date: string) =>
    new Intl.DateTimeFormat(locale.value, { dateStyle: 'full', timeZone: 'UTC' }).format(new Date(`${date}T00:00:00Z`));

const dayItems = computed(() =>
    (props.days.includes(props.day) ? props.days : [props.day, ...props.days]).map((date) => ({
        value: date,
        label: dayLabel(date),
    })),
);

function showDay(date: string): void {
    router.get('/admin/clicks', { day: date });
}

function minutes(visitor: ClickVisitor): string {
    const seconds = Math.round((Date.parse(visitor.last_at) - Date.parse(visitor.first_at)) / 1000);
    if (seconds < 60) {
        return t(':count s', { count: String(seconds) });
    }
    return t(':count min', { count: String(Math.round(seconds / 60)) });
}

const timeline = (visitor: ClickVisitor) => `/admin/clicks/${visitor.visitor}?day=${props.day}`;

// Phones keep the visitor, arrival, count and path; the rest is on the timeline.
const narrowHidden = { th: 'max-sm:hidden', td: 'max-sm:hidden' };

const columns = computed<TableColumn<ClickVisitor>[]>(() => [
    { accessorKey: 'visitor', header: t('Visitor') },
    { accessorKey: 'first_at', header: t('Arrived') },
    { accessorKey: 'last_at', header: t('Last seen'), meta: { class: narrowHidden } },
    { id: 'stayed', header: t('Stayed'), meta: { class: narrowHidden } },
    { accessorKey: 'events', header: t('Pages and clicks') },
    { id: 'open', header: '' },
]);

function pageUrl(page: number): string {
    return `/admin/clicks?day=${props.day}&page=${page}`;
}
</script>

<template>
    <PageMeta :title="t('Clicks')" />

    <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
        <USelect
            :model-value="day"
            :items="dayItems"
            class="w-72"
            :aria-label="t('Day')"
            @update:model-value="(value: string) => showDay(value)"
        />
        <p class="max-w-2xl text-sm text-muted">
            {{
                t(
                    'Each visitor is known only for one day, by a code that changes at midnight. No cookies, addresses or accounts are kept, and signed-in people aren’t recorded. Days older than :days days are deleted.',
                    { days: String(retentionDays) },
                )
            }}
        </p>
    </div>

    <div class="mb-6 grid grid-cols-3 gap-3">
        <UCard
            v-for="stat in [
                { label: t('Visitors'), value: total, icon: 'i-lucide-users' },
                { label: t('Pages opened'), value: views, icon: 'i-lucide-file-text' },
                { label: t('Clicks'), value: clicks, icon: 'i-lucide-mouse-pointer-click' },
            ]"
            :key="stat.label"
        >
            <div class="flex items-center gap-3">
                <UIcon :name="stat.icon" class="size-5 text-muted max-sm:hidden" />
                <div>
                    <p class="text-xs text-muted sm:text-sm">{{ stat.label }}</p>
                    <p class="text-xl font-semibold sm:text-2xl">{{ stat.value.toLocaleString(locale) }}</p>
                </div>
            </div>
        </UCard>
    </div>

    <div class="grid gap-6 lg:grid-cols-3">
        <section class="lg:col-span-2">
            <h2 class="mb-2 font-semibold">{{ t('Visitors') }}</h2>
            <UTable
                :data="visitors"
                :columns="columns"
                :empty="t('Nobody was recorded on this day.')"
                class="rounded-lg border border-default"
            >
                <template #visitor-cell="{ row }">
                    <ULink :to="timeline(row.original)" class="font-mono text-xs">
                        {{ row.original.visitor.slice(0, 6) }}
                    </ULink>
                </template>
                <template #first_at-cell="{ row }">
                    <LocalTime
                        :value="row.original.first_at"
                        :options="{ timeStyle: 'short' }"
                        class="whitespace-nowrap"
                    />
                </template>
                <template #last_at-cell="{ row }">
                    <LocalTime
                        :value="row.original.last_at"
                        :options="{ timeStyle: 'short' }"
                        class="whitespace-nowrap text-muted"
                    />
                </template>
                <template #stayed-cell="{ row }">
                    <span class="whitespace-nowrap text-muted">{{ minutes(row.original) }}</span>
                </template>
                <template #open-cell="{ row }">
                    <UButton
                        :to="timeline(row.original)"
                        :label="t('Path')"
                        icon="i-lucide-route"
                        size="xs"
                        color="neutral"
                        variant="outline"
                    />
                </template>
            </UTable>
            <div v-if="total > perPage" class="mt-4 flex justify-center">
                <UPagination :page="currentPage" :total="total" :items-per-page="perPage" :to="pageUrl" />
            </div>
        </section>

        <section>
            <h2 class="mb-2 font-semibold">{{ t('Most clicked') }}</h2>
            <UCard>
                <p v-if="!topElements.length" class="text-sm text-muted">{{ t('No clicks on this day.') }}</p>
                <ol v-else class="space-y-3">
                    <li v-for="(top, index) in topElements" :key="index" class="flex items-start justify-between gap-3">
                        <div class="min-w-0">
                            <p class="truncate font-medium">
                                {{ top.label || top.element || t('Somewhere on the page') }}
                            </p>
                            <p class="truncate font-mono text-xs text-muted">
                                {{ top.path }}<template v-if="top.target"> → {{ top.target }}</template>
                            </p>
                        </div>
                        <UBadge color="neutral" variant="subtle" class="shrink-0">{{ top.clicks }}</UBadge>
                    </li>
                </ol>
            </UCard>
        </section>
    </div>
</template>
