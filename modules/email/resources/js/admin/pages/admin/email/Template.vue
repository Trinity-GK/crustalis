<script setup lang="ts">
import { router, useForm, useHttp } from '@inertiajs/vue3';
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import ConfirmDelete from '@/admin/components/ConfirmDelete.vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { confirmDiscardingChanges, useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { EmailDraft, EmailPreview, EmailTemplate, EmailVersionRow } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

// Server side: modules/email/src/admin/templates.rs. The preview is compiled on the server
// (admin/previews.rs) and drawn in a sandboxed frame, so nothing in the email runs here.
const props = defineProps<{
    template: EmailTemplate | null;
    version: EmailDraft;
    history: EmailVersionRow[];
    variables: string[];
    languages: string[];
}>();

const { t, locale } = useI18n();

const form = useForm(
    props.template ? 'put' : 'post',
    props.template
        ? route('email.admin.templates.update', { template: props.template.id })
        : route('email.admin.templates.store'),
    {
        key: props.template?.key ?? '',
        name: props.template?.name ?? '',
        kind: props.template?.kind ?? 'transactional',
        locale: props.version.locale,
        subject: props.version.subject,
        preheader: props.version.preheader,
        mjml: props.version.mjml,
        note: '',
    },
);

const kinds = computed(() => [
    { label: t('Transactional'), value: 'transactional' },
    { label: t('Marketing'), value: 'marketing' },
]);
const languageItems = computed(() => props.languages.map((code) => ({ label: code, value: code })));

// A saved template opens each language's own version, so the menu doesn't edit the form: changing
// it leaves the page, asking first only when something was edited, and stays put on "no".
const language = ref(props.version.locale);

function switchLanguage(locale: unknown): void {
    if (typeof locale !== 'string') return;
    if (!props.template) {
        form.locale = locale;
        return;
    }
    if (!confirmDiscardingChanges()) {
        language.value = form.locale;
        return;
    }
    form.reset();
    router.visit(route('email.admin.templates.edit', { template: props.template.id }) + `?locale=${locale}`);
}

const samples = ref<Record<string, string>>({});
const variables = ref<string[]>(props.variables.filter((name) => !name.startsWith('unsubscribe_')));
const width = ref<'desktop' | 'mobile'>('desktop');

const preview = useHttp<
    { mjml: string; subject: string; preheader: string; values: Record<string, string> },
    EmailPreview
>('post', route('email.admin.previews.store'), { mjml: '', subject: '', preheader: '', values: {} });
const result = ref<EmailPreview | null>(null);

async function refresh(): Promise<void> {
    Object.assign(preview, {
        mjml: form.mjml,
        subject: form.subject,
        preheader: form.preheader,
        values: samples.value,
    });
    try {
        result.value = await preview.submit();
        variables.value = result.value.variables.filter((name) => !name.startsWith('unsubscribe_'));
    } catch {
        // Offline or throttled: keep the last preview; saving checks the MJML again.
    }
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(
    () => [form.mjml, form.subject, form.preheader, samples.value],
    () => {
        clearTimeout(timer);
        timer = setTimeout(refresh, 500);
    },
    { deep: true },
);
onMounted(refresh);
onBeforeUnmount(() => clearTimeout(timer));

function save(): void {
    form.submit({ preserveScroll: true, onSuccess: () => form.reset('note') });
}

const testing = ref(false);

function sendTest(): void {
    if (!props.template) return;
    router.post(
        route('email.admin.test_sends.store', { template: props.template.id }),
        { locale: form.locale, values: samples.value },
        { preserveScroll: true, onStart: () => (testing.value = true), onFinish: () => (testing.value = false) },
    );
}

function restore(version: number): void {
    if (!props.template || !confirmDiscardingChanges()) return;
    router.post(
        route('email.admin.restorations.store', { template: props.template.id }),
        { version },
        { preserveScroll: true, preserveState: false },
    );
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="template ? template.name : t('New template')" />
    <PageActions>
        <UButton
            :label="t('Templates')"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="ghost"
            :to="route('email.admin.templates.index')"
        />
        <template v-if="template">
            <UButton
                :label="t('Send a test to me')"
                icon="i-lucide-flask-conical"
                color="neutral"
                variant="outline"
                :disabled="form.isDirty"
                :title="form.isDirty ? t('Save first: the test sends the saved version.') : undefined"
                :loading="testing"
                @click="sendTest"
            />
            <ConfirmDelete
                :url="route('email.admin.templates.destroy', { template: template.id })"
                :title="t('Delete this template?')"
                :description="t('Anything that sends it by its key stops working.')"
            />
        </template>
        <UButton :label="t('Save')" icon="i-lucide-save" :loading="form.processing" @click="save" />
    </PageActions>

    <div class="grid gap-6 xl:grid-cols-2">
        <form class="space-y-4" novalidate @submit.prevent="save">
            <div class="grid gap-4 sm:grid-cols-2">
                <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
                    <UInput v-model="form.name" class="w-full" maxlength="120" />
                </UFormField>
                <UFormField
                    :label="t('Key')"
                    name="key"
                    :required="!template"
                    :help="
                        template
                            ? t('Fixed: senders find the template by it.')
                            : t('For example welcome or order.shipped.')
                    "
                    :error="form.errors.key"
                >
                    <UInput v-model="form.key" class="w-full font-mono" maxlength="64" :disabled="!!template" />
                </UFormField>
                <UFormField
                    :label="t('Kind')"
                    name="kind"
                    :help="t('Marketing email goes only to people who agreed to it, with an unsubscribe link.')"
                    :error="form.errors.kind"
                >
                    <USelect v-model="form.kind" :items="kinds" class="w-full" />
                </UFormField>
                <UFormField :label="t('Language')" name="locale" :error="form.errors.locale">
                    <USelect
                        v-model="language"
                        :items="languageItems"
                        class="w-full"
                        @update:model-value="switchLanguage"
                    />
                </UFormField>
            </div>
            <UFormField :label="t('Subject')" name="subject" required :error="form.errors.subject">
                <UInput v-model="form.subject" class="w-full" maxlength="200" />
            </UFormField>
            <UFormField
                :label="t('Preview text')"
                name="preheader"
                :help="t('The line mail apps show after the subject.')"
                :error="form.errors.preheader"
            >
                <UInput v-model="form.preheader" class="w-full" maxlength="200" />
            </UFormField>
            <UFormField
                label="MJML"
                name="mjml"
                required
                :help="
                    t(
                        'Placeholders such as {{ name }} are filled in for each email; {{ style.button }} and the rest come from the email style.',
                    )
                "
                :error="form.errors.mjml"
            >
                <UTextarea
                    v-model="form.mjml"
                    :rows="28"
                    autoresize
                    class="w-full"
                    :ui="{ base: 'font-mono text-xs' }"
                    spellcheck="false"
                />
            </UFormField>
            <UFormField :label="t('What changed')" name="note" :error="form.errors.note">
                <UInput v-model="form.note" class="w-full" maxlength="200" />
            </UFormField>
        </form>

        <div class="space-y-4">
            <div class="flex items-center justify-between gap-2">
                <p class="truncate text-sm">
                    <span class="text-muted">{{ t('Subject') }}:</span>
                    {{ result?.subject }}
                </p>
                <UFieldGroup>
                    <UButton
                        icon="i-lucide-monitor"
                        :aria-label="t('Desktop')"
                        :variant="width === 'desktop' ? 'solid' : 'outline'"
                        color="neutral"
                        @click="width = 'desktop'"
                    />
                    <UButton
                        icon="i-lucide-smartphone"
                        :aria-label="t('Mobile')"
                        :variant="width === 'mobile' ? 'solid' : 'outline'"
                        color="neutral"
                        @click="width = 'mobile'"
                    />
                </UFieldGroup>
            </div>

            <UAlert
                v-for="(problem, index) in result?.problems ?? []"
                :key="`p${index}`"
                color="error"
                variant="subtle"
                icon="i-lucide-circle-x"
                :title="problem.line ? t('Line :line', { line: problem.line }) : t('The MJML doesn’t compile')"
                :description="problem.message"
            />
            <UAlert
                v-for="(warning, index) in result?.warnings ?? []"
                :key="`w${index}`"
                color="warning"
                variant="subtle"
                icon="i-lucide-triangle-alert"
                :title="warning.line ? t('Line :line', { line: warning.line }) : t('Warning')"
                :description="warning.message"
            />

            <div class="flex justify-center rounded-lg border border-default bg-elevated p-2">
                <iframe
                    :title="t('Preview')"
                    sandbox=""
                    :srcdoc="result?.html ?? ''"
                    class="h-[640px] rounded bg-white transition-all"
                    :class="width === 'desktop' ? 'w-full' : 'w-[375px]'"
                />
            </div>

            <UCard v-if="variables.length">
                <template #header>
                    <p class="font-medium">{{ t('Sample values') }}</p>
                    <p class="text-sm text-muted">{{ t('Used in the preview and in tests.') }}</p>
                </template>
                <div class="grid gap-3 sm:grid-cols-2">
                    <UFormField v-for="name in variables" :key="name" :label="name">
                        <UInput v-model="samples[name]" class="w-full" />
                    </UFormField>
                </div>
            </UCard>

            <UCard v-if="history.length">
                <template #header>
                    <p class="font-medium">{{ t('Versions') }}</p>
                </template>
                <ul class="divide-y divide-default text-sm">
                    <li
                        v-for="(old, index) in history"
                        :key="old.id"
                        class="flex items-center justify-between gap-3 py-2"
                    >
                        <span>
                            <LocalTime :value="old.createdAt" />
                            <span v-if="old.author" class="text-muted">· {{ old.author }}</span>
                            <span v-if="old.note" class="text-muted">· {{ old.note }}</span>
                        </span>
                        <UBadge v-if="index === 0" :label="t('Current')" color="neutral" variant="subtle" />
                        <UButton
                            v-else
                            :label="t('Restore')"
                            size="xs"
                            color="neutral"
                            variant="outline"
                            @click="restore(old.id)"
                        />
                    </li>
                </ul>
            </UCard>
        </div>
    </div>
</template>
