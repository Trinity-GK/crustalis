<script setup lang="ts">
// The writing assistant in the page and entry editors. A suggestion goes into the editor's form
// only when the editor takes it, and is saved with the page like any other edit.
import { useHttp } from '@inertiajs/vue3';
import { computed, inject, ref } from 'vue';
import { editorForm } from '@modules/pages/resources/js/admin/lib/editor-form';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { AiAction, AiSuggestion } from '@/shared/types';

// From the module's `editor_panel` (modules/ai/src/lib.rs).
const props = defineProps<{ pageId: number; data: { used: number; limit: number } }>();

const { t, locale } = useI18n();
const form = inject(editorForm, null);

const request = useHttp<{ page_id: number; action: AiAction | null; title: string; body: string }, AiSuggestion>(
    'post',
    route('ai.suggestions.store'),
    { page_id: props.pageId, action: null, title: '', body: '' },
);
const suggestion = ref<AiSuggestion | null>(null);
const used = ref(props.data.used);
const failed = ref(false);

const actions = computed<{ action: AiAction; label: string; icon: string }[]>(() => [
    { action: 'search_description', label: t('Search description'), icon: 'i-lucide-search' },
    { action: 'headline', label: t('Headline'), icon: 'i-lucide-heading' },
    { action: 'summary', label: t('Summary'), icon: 'i-lucide-text-quote' },
    { action: 'shorter', label: t('Shorter'), icon: 'i-lucide-fold-vertical' },
    { action: 'simpler', label: t('Plainer'), icon: 'i-lucide-feather' },
    { action: 'proofread', label: t('Fix spelling'), icon: 'i-lucide-spell-check' },
]);

const fields = computed<Record<string, string>>(() => ({
    seo_description: t('search description'),
    title: t('title'),
    excerpt: t('excerpt'),
    body: t('body'),
}));

async function ask(action: AiAction): Promise<void> {
    if (!form) return;
    suggestion.value = null;
    request.action = action;
    request.title = form.title;
    request.body = form.body;
    request.clearErrors();
    failed.value = false;
    try {
        // A refusal, an empty page or a spent budget comes back as a validation error, and no answer.
        const answer: AiSuggestion | undefined = await request.submit();
        if (answer) {
            suggestion.value = answer;
            used.value = answer.used;
        }
    } catch {
        failed.value = true;
    }
}

function take(): void {
    if (!form || !suggestion.value) return;
    const field = suggestion.value.field as keyof typeof form;
    form[field] = suggestion.value.text;
    suggestion.value = null;
}

function number(value: number): string {
    return new Intl.NumberFormat(locale.value).format(value);
}
</script>

<template>
    <UCard v-if="form" class="mt-8 max-w-3xl">
        <template #header>
            <p class="font-medium text-highlighted">{{ t('Writing assistant') }}</p>
            <p class="text-sm text-muted">
                {{
                    t(
                        'Sends this page’s title and body to the AI service when you press a button. Nothing changes until you take a suggestion and save the page.',
                    )
                }}
            </p>
        </template>

        <div class="flex flex-wrap gap-2">
            <UButton
                v-for="item in actions"
                :key="item.action"
                :label="item.label"
                :icon="item.icon"
                size="sm"
                color="neutral"
                variant="outline"
                :loading="request.processing && request.action === item.action"
                :disabled="request.processing"
                @click="ask(item.action)"
            />
        </div>

        <p v-if="request.errors.action" class="mt-3 text-sm text-error" role="alert">{{ request.errors.action }}</p>
        <p v-else-if="failed" class="mt-3 text-sm text-error" role="alert">
            {{ t('That didn’t work. Wait a minute and try again.') }}
        </p>

        <div v-if="suggestion" class="mt-4 rounded-lg border border-default p-3" aria-live="polite">
            <p class="mb-2 text-xs text-muted">
                {{ t('Suggested :field', { field: fields[suggestion.field] ?? suggestion.field }) }}
            </p>
            <p class="text-sm break-words whitespace-pre-wrap">{{ suggestion.text }}</p>
            <div class="mt-3 flex gap-2">
                <UButton :label="t('Use this')" icon="i-lucide-check" size="sm" @click="take" />
                <UButton :label="t('Discard')" size="sm" color="neutral" variant="ghost" @click="suggestion = null" />
            </div>
        </div>

        <template #footer>
            <p class="text-xs text-muted">
                <template v-if="data.limit > 0">
                    {{
                        t(':used of :limit tokens used this month', {
                            used: number(used),
                            limit: number(data.limit),
                        })
                    }}
                </template>
                <template v-else>{{ t(':used tokens used this month', { used: number(used) }) }}</template>
            </p>
        </template>
    </UCard>
</template>
