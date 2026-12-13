<script setup lang="ts">
import { router, useForm, useHttp } from '@inertiajs/vue3';
import { onBeforeUnmount, onMounted, ref, watch } from 'vue';
import PageActions from '@/admin/components/PageActions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { confirmDiscardingChanges, useUnsavedChanges } from '@/admin/lib/unsaved';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { PdfPreview, PdfTemplateRow, PdfVersionRow } from '@/shared/types';

// Server side: modules/pdf/src/admin/templates.rs. The preview is typeset on the server with the
// template's sample data (admin/previews.rs) and comes back as pictures of its first pages: the
// admin's pages may not be framed, so a PDF can't be shown inside it.
const props = defineProps<{
    template: PdfTemplateRow;
    source: string;
    starterSource: string;
    versions: PdfVersionRow[];
}>();

const { t } = useI18n();

const form = useForm('put', route('pdf.admin.templates.update', { template: props.template.key }), {
    source: props.source,
    note: '',
});

const preview = useHttp<{ template: string; source: string }, PdfPreview>('post', route('pdf.admin.previews.store'), {
    template: props.template.key,
    source: '',
});
const result = ref<PdfPreview | null>(null);

async function refresh(): Promise<void> {
    preview.source = form.source;
    try {
        result.value = await preview.submit();
    } catch {
        // Offline or throttled: keep the last preview; saving checks the template again.
    }
}

let timer: ReturnType<typeof setTimeout> | undefined;
watch(
    () => form.source,
    () => {
        clearTimeout(timer);
        timer = setTimeout(refresh, 700);
    },
);
onMounted(refresh);
onBeforeUnmount(() => clearTimeout(timer));

function save(): void {
    form.submit({ preserveScroll: true, onSuccess: () => form.reset('note') });
}

function restore(version: number | null): void {
    if (!confirmDiscardingChanges()) return;
    router.post(
        route('pdf.admin.restorations.store', { template: props.template.key }),
        { version },
        { preserveScroll: true, preserveState: false },
    );
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="t(template.name)" />
    <PageActions>
        <UButton
            :label="t('PDF templates')"
            icon="i-lucide-arrow-left"
            color="neutral"
            variant="ghost"
            :to="route('pdf.admin.templates.index')"
        />
        <UButton
            :label="t('Open as PDF')"
            icon="i-lucide-external-link"
            color="neutral"
            variant="outline"
            :href="route('pdf.admin.samples.show', { template: template.key })"
            target="_blank"
            external
        />
        <UButton :label="t('Save')" icon="i-lucide-save" :loading="form.processing" @click="save" />
    </PageActions>

    <p class="mb-4 max-w-3xl text-sm text-muted">
        {{ t(template.description) }}
        {{
            t(
                'Templates are written in Typst. They import site.typ for the site’s look and read their data from data.json; the preview fills them with sample data.',
            )
        }}
    </p>

    <div class="grid gap-6 xl:grid-cols-2">
        <form class="space-y-4" @submit.prevent="save">
            <UFormField :label="t('Typst markup')" name="source" :error="form.errors.source">
                <UTextarea
                    v-model="form.source"
                    :rows="30"
                    autoresize
                    class="w-full"
                    :ui="{ base: 'font-mono text-xs' }"
                    spellcheck="false"
                />
            </UFormField>
            <UFormField :label="t('What changed')" name="note" :error="form.errors.note">
                <UInput v-model="form.note" class="w-full" maxlength="255" />
            </UFormField>
        </form>

        <div class="space-y-3">
            <h2 class="text-sm font-semibold">{{ t('Preview') }}</h2>
            <UAlert
                v-if="result?.problem"
                color="error"
                variant="subtle"
                icon="i-lucide-circle-alert"
                :title="t('The template doesn’t typeset')"
                :description="result.problem"
            />
            <p v-else-if="!result" class="text-sm text-muted">{{ t('Typesetting…') }}</p>
            <img
                v-for="(page, index) in result?.pages ?? []"
                :key="index"
                :src="page"
                :alt="t('Page :number of the preview', { number: String(index + 1) })"
                class="w-full rounded border border-default bg-white shadow-sm"
            />
        </div>
    </div>

    <section class="mt-8 max-w-3xl">
        <h2 class="mb-2 text-sm font-semibold">{{ t('Saved versions') }}</h2>
        <ul class="divide-y divide-default rounded-lg border border-default">
            <li v-for="version in versions" :key="version.id" class="flex items-center gap-3 px-3 py-2 text-sm">
                <LocalTime :value="version.createdAt" />
                <span class="text-muted">{{ version.by ?? t('Someone since removed') }}</span>
                <span class="min-w-0 flex-1 truncate">{{ version.note }}</span>
                <UButton
                    :label="t('Restore')"
                    size="xs"
                    color="neutral"
                    variant="outline"
                    @click="restore(version.id)"
                />
            </li>
            <li class="flex items-center gap-3 px-3 py-2 text-sm">
                <span class="flex-1 text-muted">{{ t('As the module ships it') }}</span>
                <UButton
                    :label="t('Restore')"
                    size="xs"
                    color="neutral"
                    variant="outline"
                    :disabled="form.source === starterSource && versions.length === 0"
                    @click="restore(null)"
                />
            </li>
        </ul>
    </section>
</template>
