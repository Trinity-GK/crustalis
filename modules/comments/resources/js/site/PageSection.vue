<script setup lang="ts">
import { Link, useForm, usePage } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import HoneypotFields from '@/site/components/HoneypotFields.vue';
import ReportButton from '@/site/components/ReportButton.vue';
import InputError from '@/site/components/InputError.vue';
import TurnstileWidget from '@/site/components/TurnstileWidget.vue';
import { Button } from '@/site/components/ui/button';
import { Input } from '@/site/components/ui/input';
import { Label } from '@/site/components/ui/label';
import { useI18n } from '@/shared/i18n';
import { usePublicRealtime } from '@/shared/realtime';
import { route } from '@/shared/routes';
import type { CommentView, Honeypot } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

// Comments under a page, from the comments module's `page_section` (modules/comments/src/lib.rs).
// `html` is the server's sanitised Markdown subset. New approved comments arrive live.
const props = defineProps<{
    data: {
        pageId: number;
        comments: CommentView[];
        guests: boolean;
        honeypot: Honeypot;
        turnstile: string | null;
    };
}>();

const { t } = useI18n();
const page = usePage();
const user = computed(() => page.props.auth.user);
const comments = ref<CommentView[]>([...props.data.comments]);
const replyingTo = ref<CommentView | null>(null);
const captcha = ref<InstanceType<typeof TurnstileWidget>>();

const threads = computed(() =>
    comments.value
        .filter((comment) => comment.parentId === null)
        .map((comment) => ({
            comment,
            replies: comments.value.filter((reply) => reply.parentId === comment.id),
        })),
);

usePublicRealtime<{ comment: CommentView }>(`comments.${props.data.pageId}`, 'CommentPublished', ({ comment }) => {
    if (!comments.value.some((known) => known.id === comment.id)) {
        comments.value = [...comments.value, comment];
    }
});

const form = useForm({
    page_id: props.data.pageId,
    parent_id: null as number | null,
    name: '',
    email: '',
    body: '',
    website: '',
    form_token: props.data.honeypot.token,
    captcha: '',
});

function reply(comment: CommentView): void {
    replyingTo.value = comment;
    document.getElementById('comment-body')?.focus();
}

function send(): void {
    form.parent_id = replyingTo.value?.id ?? null;
    form.post(route('comments.site.store'), {
        preserveScroll: true,
        onSuccess: () => {
            form.reset('body', 'parent_id');
            replyingTo.value = null;
        },
        onFinish: () => captcha.value?.reset(),
    });
}
</script>

<template>
    <section class="mt-12 border-t pt-8" aria-labelledby="comments-heading">
        <h2 id="comments-heading" class="mb-6 text-2xl font-semibold tracking-tight">
            {{ t('Comments') }} <span class="text-muted-foreground">({{ comments.length }})</span>
        </h2>

        <p v-if="!comments.length" class="mb-8 text-muted-foreground">{{ t('No comments yet. Be the first.') }}</p>

        <ol class="mb-10 space-y-6">
            <li v-for="thread in threads" :key="thread.comment.id">
                <article :id="`comment-${thread.comment.id}`" class="space-y-2">
                    <p class="text-sm">
                        <strong>{{ thread.comment.name }}</strong>
                        <span class="text-muted-foreground">
                            · <LocalTime :value="thread.comment.createdAt" :options="{ dateStyle: 'medium' }" utc />
                        </span>
                    </p>
                    <!-- eslint-disable-next-line vue/no-v-html -- sanitised on the server -->
                    <div class="prose prose-sm max-w-none dark:prose-invert" v-html="thread.comment.html" />
                    <div class="flex flex-wrap items-start gap-4">
                        <button
                            type="button"
                            class="text-sm text-primary underline-offset-4 hover:underline"
                            @click="reply(thread.comment)"
                        >
                            {{ t('Reply') }}
                        </button>
                        <ReportButton module="comments" kind="comment" :subject-id="thread.comment.id" />
                    </div>
                </article>
                <ol v-if="thread.replies.length" class="mt-4 space-y-4 border-l pl-6">
                    <li
                        v-for="answer in thread.replies"
                        :id="`comment-${answer.id}`"
                        :key="answer.id"
                        class="space-y-2"
                    >
                        <p class="text-sm">
                            <strong>{{ answer.name }}</strong>
                            <span class="text-muted-foreground">
                                · <LocalTime :value="answer.createdAt" :options="{ dateStyle: 'medium' }" utc />
                            </span>
                        </p>
                        <!-- eslint-disable-next-line vue/no-v-html -- sanitised on the server -->
                        <div class="prose prose-sm max-w-none dark:prose-invert" v-html="answer.html" />
                        <ReportButton module="comments" kind="comment" :subject-id="answer.id" />
                    </li>
                </ol>
            </li>
        </ol>

        <p v-if="!user && !data.guests" class="text-muted-foreground">
            <Link href="/login" class="underline underline-offset-4">{{ t('Sign in to comment.') }}</Link>
        </p>

        <form v-else class="relative grid max-w-xl gap-4" novalidate @submit.prevent="send">
            <h3 class="font-semibold">
                {{ replyingTo ? t('Reply to :name', { name: replyingTo.name }) : t('Leave a comment') }}
                <button
                    v-if="replyingTo"
                    type="button"
                    class="ml-2 text-sm font-normal text-muted-foreground underline"
                    @click="replyingTo = null"
                >
                    {{ t('Cancel') }}
                </button>
            </h3>
            <HoneypotFields v-model:trap="form.website" :field="data.honeypot.field" />

            <template v-if="!user">
                <div class="grid gap-2">
                    <Label for="comment-name">{{ t('Name') }}</Label>
                    <Input
                        id="comment-name"
                        v-model="form.name"
                        autocomplete="name"
                        maxlength="80"
                        :aria-invalid="Boolean(form.errors.name)"
                    />
                    <InputError :message="form.errors.name" />
                </div>
                <div class="grid gap-2">
                    <Label for="comment-email">{{ t('Email (not shown)') }}</Label>
                    <Input
                        id="comment-email"
                        v-model="form.email"
                        type="email"
                        autocomplete="email"
                        maxlength="255"
                        :aria-invalid="Boolean(form.errors.email)"
                    />
                    <InputError :message="form.errors.email" />
                </div>
            </template>

            <div class="grid gap-2">
                <Label for="comment-body">{{ t('Comment') }}</Label>
                <textarea
                    id="comment-body"
                    v-model="form.body"
                    rows="5"
                    maxlength="5000"
                    class="w-full rounded-md border border-input bg-transparent px-3 py-2 text-base shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50 aria-invalid:border-destructive md:text-sm"
                    :aria-invalid="Boolean(form.errors.body)"
                />
                <p class="text-sm text-muted-foreground">
                    {{ t('Markdown works: *italic*, **bold**, `code`, [links](https://…), lists and quotes.') }}
                </p>
                <InputError :message="form.errors.body" />
            </div>

            <div v-if="data.turnstile" class="grid gap-2">
                <TurnstileWidget ref="captcha" v-model="form.captcha" :site-key="data.turnstile" />
                <InputError :message="form.errors.captcha" />
            </div>

            <div>
                <Button type="submit" :disabled="form.processing">{{ t('Post comment') }}</Button>
                <InputError :message="form.errors.form_token" class="mt-2" />
            </div>
        </form>
    </section>
</template>
