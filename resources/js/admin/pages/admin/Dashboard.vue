<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import { computed } from 'vue';
import type { AnalyticsSummary, Approval, AuditEntry } from '@/shared/types';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';

const props = defineProps<{
    stats: { users: number; pages: number; published: number; media: number; brokenLinks: number };
    activity: AuditEntry[];
    approvals: Approval[];
    /** Null without `analytics.view`, or while counting is off in Settings. */
    analytics: AnalyticsSummary | null;
}>();

const { t, locale } = useI18n();

const cards = computed(() => [
    { label: t('Users'), value: props.stats.users, icon: 'i-lucide-users' },
    { label: t('Pages'), value: props.stats.pages, icon: 'i-lucide-file-text' },
    { label: t('Published'), value: props.stats.published, icon: 'i-lucide-globe' },
    { label: t('Images'), value: props.stats.media, icon: 'i-lucide-image' },
]);

const periods = computed(() =>
    props.analytics
        ? [
              { label: t('Views, 7 days'), value: props.analytics.last7.views },
              { label: t('Visitors, 7 days'), value: props.analytics.last7.visitors },
              { label: t('Views, 30 days'), value: props.analytics.last30.views },
              { label: t('Visitors, 30 days'), value: props.analytics.last30.visitors },
          ]
        : [],
);
</script>

<template>
    <PageMeta :title="t('Overview')" />
    <div class="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <UCard v-for="card in cards" :key="card.icon">
            <div class="flex items-center gap-3">
                <UIcon :name="card.icon" class="size-6 text-primary" />
                <div>
                    <p class="text-sm text-muted">{{ card.label }}</p>
                    <p class="text-2xl font-semibold text-highlighted">{{ card.value }}</p>
                </div>
            </div>
        </UCard>
    </div>

    <UAlert
        v-if="stats.brokenLinks > 0"
        class="mt-6"
        color="warning"
        variant="subtle"
        icon="i-lucide-unlink"
        :title="t(':count broken links in published pages', { count: String(stats.brokenLinks) })"
        :actions="[{ label: t('Show'), to: '/admin/links', color: 'warning', variant: 'outline' }]"
    />

    <UCard v-if="analytics" class="mt-6">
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
                <ul v-if="analytics.topPages.length" class="divide-y divide-default text-sm">
                    <li
                        v-for="page in analytics.topPages"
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
                <ul v-if="analytics.topReferrers.length" class="divide-y divide-default text-sm">
                    <li
                        v-for="referrer in analytics.topReferrers"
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

    <UCard v-if="approvals.length" class="mt-6">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Waiting for your approval') }}</p>
        </template>
        <ul class="divide-y divide-default">
            <li
                v-for="approval in approvals"
                :key="`${approval.pageId}-${approval.locale}`"
                class="flex items-center justify-between gap-4 py-2 text-sm"
            >
                <div class="min-w-0">
                    <ULink :to="`/admin/pages/${approval.pageId}/edit`" class="font-medium text-highlighted">
                        {{ approval.pageTitle }}
                    </ULink>
                    <p class="text-xs text-muted">
                        {{ approval.locale ? (LANGUAGE_NAMES[approval.locale] ?? approval.locale) : t('Original') }}
                        · {{ approval.authorName ?? t('Unknown') }}
                    </p>
                </div>
                <span class="shrink-0 text-xs text-muted">{{
                    new Date(approval.updatedAt).toLocaleString(locale)
                }}</span>
            </li>
        </ul>
    </UCard>

    <UCard class="mt-6">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Recent activity') }}</p>
        </template>
        <ul v-if="activity.length" class="divide-y divide-default">
            <li v-for="entry in activity" :key="entry.id" class="flex items-center justify-between gap-4 py-2 text-sm">
                <span>{{ entry.description }}</span>
                <span class="shrink-0 text-xs text-muted">{{ new Date(entry.created_at).toLocaleString(locale) }}</span>
            </li>
        </ul>
        <p v-else class="text-sm text-muted">{{ t('Nothing yet.') }}</p>
    </UCard>
</template>
