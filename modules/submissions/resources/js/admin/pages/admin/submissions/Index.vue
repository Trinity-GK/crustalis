<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Paginated, QueuedSubmission, SubmissionState } from '@/shared/types';

// Members' entries, waiting ones first (modules/submissions/src/admin/mod.rs).
const props = defineProps<{
    submissions: Paginated<QueuedSubmission>;
    waiting: number;
    filters: { state: string };
}>();

const { t } = useI18n();
const state = ref(props.filters.state);

const tabs = computed(() => [
    { label: `${t('Waiting for review')} (${props.waiting})`, value: 'waiting' },
    { label: t('Live'), value: 'live' },
    { label: t('Sent back'), value: 'returned' },
    { label: t('Drafts'), value: 'draft' },
    { label: t('All'), value: 'all' },
]);

const states = computed<Record<SubmissionState, { label: string; color: 'warning' | 'success' | 'error' | 'neutral' }>>(
    () => ({
        draft: { label: t('Draft'), color: 'neutral' },
        waiting: { label: t('Waiting for review'), color: 'warning' },
        live: { label: t('Live'), color: 'success' },
        returned: { label: t('Sent back'), color: 'error' },
    }),
);

function load(): void {
    router.get(
        route('submissions.admin.index'),
        { state: state.value === 'waiting' ? undefined : state.value },
        { preserveScroll: true, preserveState: true },
    );
}

function pageUrl(page: number): string {
    const query = new URLSearchParams({ page: String(page) });
    if (props.filters.state !== 'waiting') query.set('state', props.filters.state);
    return `${route('submissions.admin.index')}?${query}`;
}
</script>

<template>
    <PageMeta :title="t('Submissions')" />
    <div class="mb-4 flex flex-wrap items-center justify-between gap-3">
        <UTabs v-model="state" :items="tabs" :content="false" class="w-full max-w-2xl" @update:model-value="load" />
        <UButton
            :to="route('submissions.admin.types.index')"
            :label="t('What members can post')"
            icon="i-lucide-settings-2"
            color="neutral"
            variant="outline"
        />
    </div>

    <p v-if="!submissions.data.length" class="text-muted">
        {{ filters.state === 'waiting' ? t('Nothing is waiting for review.') : t('Nothing here.') }}
    </p>

    <div class="max-w-3xl space-y-3">
        <UCard v-for="submission in submissions.data" :key="submission.id">
            <div class="flex flex-wrap items-center gap-4">
                <div class="min-w-0 flex-1">
                    <Link
                        :href="route('submissions.admin.show', { submission: submission.id })"
                        class="font-medium text-highlighted hover:underline"
                    >
                        {{ submission.title }}
                    </Link>
                    <p class="text-sm text-muted">
                        {{ submission.kind }} · {{ submission.member }}
                        <template v-if="submission.sentAt">
                            · {{ t('Sent') }} <LocalTime :value="submission.sentAt" />
                        </template>
                    </p>
                </div>
                <UBadge :color="states[submission.state].color" variant="subtle">{{
                    states[submission.state].label
                }}</UBadge>
            </div>
        </UCard>
    </div>

    <div v-if="submissions.last_page > 1" class="mt-4 flex justify-center">
        <UPagination :page="submissions.current_page" :total="submissions.total" :items-per-page="30" :to="pageUrl" />
    </div>
</template>
