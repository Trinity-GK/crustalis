<script setup lang="ts">
// The editor's Checks panel: the Rust content checks (src/support/content_checks.rs) run on the
// fields as they're typed, a moment after the last keystroke.
import { useHttp } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, ref, watch } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { ContentCheckResult, Problem } from '@/shared/types';

type Checked = {
    title: string;
    body: string;
    excerpt: string;
    seo_title: string;
    seo_description: string;
    seo_image_id: number | null;
};

const props = defineProps<{ form: Checked; blocking: boolean }>();
const problems = defineModel<Problem[]>('problems', { required: true });

const { t } = useI18n();

const request = useHttp<Checked, ContentCheckResult>('post', route('pages.admin.content_checks.store'), {
    title: '',
    body: '',
    excerpt: '',
    seo_title: '',
    seo_description: '',
    seo_image_id: null,
});

const fields = computed<Checked>(() => ({
    title: props.form.title,
    body: props.form.body,
    excerpt: props.form.excerpt,
    seo_title: props.form.seo_title,
    seo_description: props.form.seo_description,
    seo_image_id: props.form.seo_image_id,
}));

let timer: ReturnType<typeof setTimeout> | undefined;

async function check(): Promise<void> {
    Object.assign(request, fields.value);
    try {
        problems.value = (await request.submit()).problems;
    } catch {
        // A failed check (offline, throttled) keeps the last list; the save runs them again.
    }
}

watch(
    fields,
    () => {
        clearTimeout(timer);
        timer = setTimeout(check, 600);
    },
    { deep: true },
);

onBeforeUnmount(() => clearTimeout(timer));

const errors = computed(() => problems.value.filter((problem) => problem.severity === 'error').length);
const warnings = computed(() => problems.value.length - errors.value);

// Publishing with errors asks first, unless the site's settings block it (the server then refuses).
const confirming = ref(false);
let pending: (() => void) | null = null;

function guard(publishing: boolean, save: () => void): void {
    if (publishing && errors.value > 0 && !props.blocking) {
        pending = save;
        confirming.value = true;
        return;
    }
    save();
}

function publishAnyway(): void {
    confirming.value = false;
    pending?.();
    pending = null;
}

defineExpose({ guard });
</script>

<template>
    <UCard data-testid="content-checks" :ui="{ body: 'p-0 sm:p-0' }">
        <template #header>
            <div class="flex items-center justify-between gap-3">
                <h2 class="font-semibold text-highlighted">{{ t('Checks') }}</h2>
                <div class="flex gap-1.5">
                    <UBadge
                        v-if="errors"
                        color="error"
                        variant="subtle"
                        :label="t('Errors: :count', { count: String(errors) })"
                    />
                    <UBadge
                        v-if="warnings"
                        color="warning"
                        variant="subtle"
                        :label="t('Warnings: :count', { count: String(warnings) })"
                    />
                </div>
            </div>
            <p v-if="blocking && errors" class="mt-1 text-sm text-error">
                {{ t('Fix the errors before publishing.') }}
            </p>
        </template>

        <p v-if="!problems.length" class="flex items-center gap-2 p-4 text-sm text-muted">
            <UIcon name="i-lucide-circle-check" class="size-4 text-success" />
            {{ t('No problems found.') }}
        </p>
        <ul v-else class="divide-y divide-default">
            <li v-for="(problem, index) in problems" :key="index" class="flex gap-3 p-4 text-sm">
                <UIcon
                    :name="problem.severity === 'error' ? 'i-lucide-circle-x' : 'i-lucide-triangle-alert'"
                    class="mt-0.5 size-4 shrink-0"
                    :class="problem.severity === 'error' ? 'text-error' : 'text-warning'"
                />
                <div class="min-w-0">
                    <p class="break-words text-highlighted">
                        <span class="sr-only">{{ problem.severity === 'error' ? t('Error') : t('Warning') }}: </span>
                        {{ problem.message }}
                    </p>
                    <p class="mt-0.5 text-muted">{{ problem.hint }}</p>
                </div>
            </li>
        </ul>
    </UCard>

    <UModal
        v-model:open="confirming"
        :title="t('Publish with errors?')"
        :description="
            t('The checks found :count errors. Visitors will see the page as it is.', { count: String(errors) })
        "
    >
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Keep editing')" color="neutral" variant="outline" @click="confirming = false" />
                <UButton :label="t('Publish anyway')" color="error" @click="publishAnyway" />
            </div>
        </template>
    </UModal>
</template>
