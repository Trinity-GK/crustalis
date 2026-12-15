<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { SubmissionState } from '@/shared/types';

// In the content editor of a member's entry, for staff who review them (modules/submissions/src/lib.rs).
const props = defineProps<{
    pageId: number;
    data: { id: number; state: SubmissionState; reason: string | null; member: string | null };
}>();

const { t } = useI18n();
const state = computed(
    () =>
        ({
            draft: t('Draft: its member hasn’t sent it yet'),
            waiting: t('Waiting for review'),
            live: t('Live'),
            returned: t('Sent back'),
        })[props.data.state],
);
</script>

<template>
    <UCard class="mt-8 max-w-3xl">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Member entry') }}</p>
            <p class="text-sm text-muted">
                {{ t('Written by :name.', { name: data.member ?? t('a deleted member') }) }}
            </p>
        </template>
        <p class="text-sm">{{ state }}</p>
        <p v-if="data.state === 'returned' && data.reason" class="mt-1 text-sm whitespace-pre-line text-muted">
            {{ t('Reason: :reason', { reason: data.reason }) }}
        </p>
        <UButton
            :to="route('submissions.admin.show', { submission: data.id })"
            :label="t('Review in Submissions')"
            icon="i-lucide-inbox"
            color="neutral"
            variant="outline"
            size="sm"
            class="mt-3"
        />
    </UCard>
</template>
