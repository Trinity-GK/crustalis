<script setup lang="ts">
// A global's values (support/globals.rs checks them like an item's fields). In another language
// only its text fields are offered; left empty, they show the original's.
import type { TabsItem } from '@nuxt/ui';
import { router, useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import ContentFields from '@modules/pages/resources/js/admin/components/ContentFields.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { emptyValue, type FieldValue } from '@modules/pages/resources/js/admin/lib/content-fields';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { LANGUAGE_NAMES, useI18n } from '@/shared/i18n';
import type { ContentField, ContentFieldPreviews } from '@/shared/types';

const props = defineProps<{
    global: { id: number; key: string; name: string };
    fields: ContentField[];
    translatable: string[];
    values: Record<string, unknown>;
    original: Record<string, unknown>;
    previews: ContentFieldPreviews;
    /** Another of the site's languages being edited; `null` for the original. (Not `locale`, which
     * is the shared prop holding the interface language.) */
    language: string | null;
    languages: { original: string; translations: string[] };
}>();

const { t } = useI18n();

// A translation only has the text fields, none of them required.
const shown = computed(() =>
    props.language
        ? props.fields
              .filter((field) => props.translatable.includes(field.key))
              .map((field) => ({ ...field, required: false }))
        : props.fields,
);

const form = useForm('put', `/admin/globals/${props.global.id}`, {
    locale: props.language ?? '',
    fields: Object.fromEntries(
        shown.value.map((field) => [
            field.key,
            (props.values[field.key] as FieldValue | undefined) ?? emptyValue(field),
        ]),
    ) as Record<string, FieldValue>,
});

const tabs = computed<TabsItem[]>(() => [
    { label: LANGUAGE_NAMES[props.languages.original] ?? props.languages.original, value: 'original' },
    ...props.languages.translations.map((code) => ({ label: LANGUAGE_NAMES[code] ?? code, value: code })),
]);

function switchTo(value: string | number): void {
    const locale = String(value);
    router.get(`/admin/globals/${props.global.id}/edit`, locale === 'original' ? {} : { locale });
}

const errors = computed(() => form.errors as Record<string, string | undefined>);

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="global.name" />

    <UTabs
        v-if="languages.translations.length > 0 && translatable.length > 0"
        :model-value="language ?? 'original'"
        :items="tabs"
        variant="link"
        :content="false"
        class="mb-6 max-w-3xl"
        @update:model-value="switchTo"
    />

    <form class="max-w-3xl space-y-5" @submit.prevent="form.submit({ preserveScroll: true })">
        <p v-if="language" class="text-sm text-muted">
            {{ t("The text in this language. Fields left empty show the original's; the rest is shared.") }}
        </p>
        <p v-if="errors.locale" class="text-sm text-error">{{ errors.locale }}</p>
        <ContentFields v-model="form.fields" :fields="shown" :previews :errors />
        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/globals" />
        </div>
    </form>
</template>
