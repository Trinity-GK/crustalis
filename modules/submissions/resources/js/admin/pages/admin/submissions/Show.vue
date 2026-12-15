<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ReviewedSubmission, ShownFile } from '@/shared/types';

// One member's entry as staff review it (modules/submissions/src/admin/mod.rs). `body` and Markdown
// fields are the server's sanitised HTML, as the site shows them.
const props = defineProps<{
    submission: ReviewedSubmission;
    canPublish: boolean;
}>();

const { t } = useI18n();
const returning = ref(false);
const form = useForm({ decision: '', reason: '', version: props.submission.version });

const decidable = computed(() => !props.submission.trashed);
const states = computed(() => ({
    draft: t('Draft: its member hasn’t sent it yet'),
    waiting: t('Waiting for review'),
    live: t('Live'),
    returned: t('Sent back'),
}));

function decide(decision: 'approve' | 'return'): void {
    form.decision = decision;
    form.post(route('submissions.admin.decisions.store', { submission: props.submission.id }), {
        preserveScroll: true,
        onSuccess: () => {
            returning.value = false;
            form.reset('reason');
            form.version = props.submission.version;
        },
    });
}

const files = (value: unknown) => value as ShownFile[];
const errors = computed(() => Object.values(form.errors).filter(Boolean));
</script>

<template>
    <PageMeta :title="submission.title" />
    <div class="max-w-3xl space-y-6">
        <UButton
            :to="route('submissions.admin.index')"
            :label="t('Submissions')"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="ghost"
            size="sm"
        />

        <UCard>
            <div class="flex flex-wrap items-start gap-3">
                <div class="min-w-0 flex-1">
                    <p class="text-sm text-muted">{{ submission.kind }} · {{ submission.member }}</p>
                    <p class="mt-1 text-sm">
                        {{ states[submission.state] }}
                        <template v-if="submission.sentAt">
                            · {{ t('Sent') }} <LocalTime :value="submission.sentAt" />
                        </template>
                    </p>
                    <p v-if="submission.reason" class="mt-1 text-sm text-muted">
                        {{ t('Reason given:') }} {{ submission.reason }}
                    </p>
                    <UAlert
                        v-if="submission.trashed"
                        class="mt-2"
                        color="warning"
                        variant="subtle"
                        :title="t('This entry is in the trash: restore it in the content editor to decide on it.')"
                    />
                </div>
                <div class="flex flex-wrap gap-2">
                    <UButton
                        v-if="submission.url"
                        :to="submission.url"
                        target="_blank"
                        :label="t('See it on the site')"
                        icon="i-lucide-external-link"
                        color="neutral"
                        variant="outline"
                        size="sm"
                    />
                    <UButton
                        :to="submission.editUrl"
                        :label="t('Open in the editor')"
                        icon="i-lucide-pencil"
                        color="neutral"
                        variant="outline"
                        size="sm"
                    />
                </div>
            </div>

            <div
                v-if="decidable && (submission.state === 'waiting' || submission.state === 'live')"
                class="mt-4 space-y-3"
            >
                <div class="flex flex-wrap gap-2">
                    <UButton
                        v-if="submission.state === 'waiting'"
                        :label="t('Approve and publish')"
                        icon="i-lucide-check"
                        :disabled="!canPublish"
                        :loading="form.processing && form.decision === 'approve'"
                        @click="decide('approve')"
                    />
                    <UButton
                        :label="submission.state === 'live' ? t('Take down…') : t('Send back…')"
                        icon="i-lucide-undo-2"
                        color="error"
                        variant="outline"
                        @click="returning = !returning"
                    />
                </div>
                <p v-if="submission.state === 'waiting' && !canPublish" class="text-sm text-muted">
                    {{ t('Your role can’t publish this type, so someone who can must approve it.') }}
                </p>
                <form v-if="returning" class="space-y-2" @submit.prevent="decide('return')">
                    <UFormField
                        :label="t('Why? Its member sees this.')"
                        name="reason"
                        :error="form.errors.reason"
                        required
                    >
                        <UTextarea v-model="form.reason" :rows="3" :maxlength="1000" class="w-full" autofocus />
                    </UFormField>
                    <UButton
                        type="submit"
                        :label="submission.state === 'live' ? t('Take it down') : t('Send it back')"
                        color="error"
                        :loading="form.processing && form.decision === 'return'"
                    />
                </form>
                <UAlert
                    v-if="errors.length && !form.errors.reason"
                    color="error"
                    variant="subtle"
                    :title="errors.join(' ')"
                />
            </div>
        </UCard>

        <UCard>
            <h1 class="text-2xl font-semibold text-highlighted">{{ submission.title }}</h1>
            <p v-if="submission.summary" class="mt-2 text-muted">{{ submission.summary }}</p>
            <dl v-if="submission.fields.length" class="mt-4 grid gap-2 text-sm">
                <div v-for="field in submission.fields" :key="field.key" class="grid gap-1 sm:grid-cols-[10rem_1fr]">
                    <dt class="font-medium">{{ t(field.label) }}</dt>
                    <dd>
                        <!-- eslint-disable-next-line vue/no-v-html -- the server's sanitised Markdown -->
                        <div
                            v-if="field.kind === 'markdown'"
                            class="prose prose-sm dark:prose-invert"
                            v-html="field.value"
                        />
                        <div v-else-if="field.kind === 'media'" class="flex flex-wrap gap-2">
                            <a v-for="file in files(field.value)" :key="file.url" :href="file.url" target="_blank">
                                <img :src="file.url" :alt="file.alt" class="size-24 rounded object-cover" />
                            </a>
                        </div>
                        <span v-else-if="field.kind === 'toggle'">{{ t('Yes') }}</span>
                        <span v-else-if="field.kind === 'phone'">{{ (field.value as { text: string }).text }}</span>
                        <span v-else>{{ field.value }}</span>
                    </dd>
                </div>
            </dl>
            <!-- eslint-disable-next-line vue/no-v-html -- the server's sanitised Markdown -->
            <div class="prose mt-6 max-w-none dark:prose-invert" v-html="submission.body" />
        </UCard>
    </div>
</template>
