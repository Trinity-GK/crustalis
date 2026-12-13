<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import ExportButton from '@/admin/components/ExportButton.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ModeratedComment, Paginated } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

// The moderation queue (modules/comments/src/admin.rs). `html` is the server's sanitised Markdown.
const props = defineProps<{
    comments: Paginated<ModeratedComment>;
    counts: Record<'pending' | 'approved' | 'spam', number>;
    filter: 'pending' | 'approved' | 'spam';
}>();

const { t } = useI18n();
const status = ref(props.filter);

const tabs = computed(() => [
    { label: `${t('Waiting')} (${props.counts.pending})`, value: 'pending' },
    { label: `${t('Approved')} (${props.counts.approved})`, value: 'approved' },
    { label: `${t('Spam')} (${props.counts.spam})`, value: 'spam' },
]);

function show(value: string | number): void {
    router.get(route('comments.admin.index'), { status: value }, { preserveScroll: true });
}

// The comment and button being saved, for its spinner.
const busy = ref<string | null>(null);

function moderate(comment: ModeratedComment, to: 'approved' | 'spam' | 'pending'): void {
    router.put(
        route('comments.admin.update', { comment: comment.id }),
        { status: to },
        {
            preserveScroll: true,
            onStart: () => (busy.value = `${comment.id}:${to}`),
            onFinish: () => (busy.value = null),
        },
    );
}
</script>

<template>
    <PageMeta :title="t('Comments')" />
    <ExportButton list="comments" />
    <UTabs v-model="status" :items="tabs" :content="false" class="mb-4 w-full max-w-md" @update:model-value="show" />

    <p v-if="!comments.data.length" class="text-muted">{{ t('Nothing here.') }}</p>

    <div class="max-w-3xl space-y-3">
        <UCard v-for="comment in comments.data" :key="comment.id">
            <div class="mb-2 flex flex-wrap items-baseline gap-x-2 text-sm">
                <strong class="text-highlighted">{{ comment.name }}</strong>
                <span class="text-muted">&lt;{{ comment.email }}&gt;</span>
                <span class="text-muted">· <LocalTime :value="comment.created_at" /></span>
                <span v-if="comment.parent_id" class="text-muted">· {{ t('Reply') }}</span>
            </div>
            <p
                v-if="comment.replyingTo"
                class="mb-2 border-s-2 border-default ps-2 text-xs whitespace-pre-line text-muted"
            >
                {{ t('In reply to :comment', { comment: comment.replyingTo }) }}
            </p>
            <!-- eslint-disable-next-line vue/no-v-html -- sanitised on the server -->
            <div class="prose prose-sm max-w-none dark:prose-invert" v-html="comment.html" />
            <p class="mt-2 text-sm text-muted">
                {{ t('Page') }}:
                <ULink v-if="comment.pageUrl" :to="comment.pageUrl" target="_blank">{{ comment.pageTitle }}</ULink>
                <span v-else>{{ comment.pageTitle ?? '—' }}</span>
            </p>
            <div class="mt-3 flex flex-wrap gap-2">
                <UButton
                    v-if="comment.status !== 'approved'"
                    :label="t('Approve')"
                    icon="i-lucide-check"
                    size="sm"
                    :loading="busy === `${comment.id}:approved`"
                    @click="moderate(comment, 'approved')"
                />
                <UButton
                    v-if="comment.status !== 'spam'"
                    :label="t('Spam')"
                    icon="i-lucide-shield-alert"
                    color="neutral"
                    variant="outline"
                    size="sm"
                    :loading="busy === `${comment.id}:spam`"
                    @click="moderate(comment, 'spam')"
                />
                <UButton
                    v-if="comment.status === 'approved'"
                    :label="t('Hide again')"
                    icon="i-lucide-eye-off"
                    color="neutral"
                    variant="outline"
                    size="sm"
                    :loading="busy === `${comment.id}:pending`"
                    @click="moderate(comment, 'pending')"
                />
                <ConfirmDelete
                    :url="route('comments.admin.destroy', { comment: comment.id })"
                    :title="t('Delete this comment?')"
                    :description="t('Its replies are deleted with it.')"
                />
            </div>
        </UCard>
    </div>

    <div v-if="comments.last_page > 1" class="mt-4 flex justify-center">
        <UPagination
            :page="comments.current_page"
            :total="comments.total"
            :items-per-page="30"
            :to="(page: number) => `${route('comments.admin.index')}?status=${status}&page=${page}`"
        />
    </div>
</template>
