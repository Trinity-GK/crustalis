<script setup lang="ts">
// A content type's own fields in the entry form, each drawn by its kind (ContentFieldInput.vue,
// src/support/content_types.rs): the server checks every value again, so this only helps editors
// get it right the first time. Files come from the media library and items from the page search,
// by id.
import ContentFieldInput from '@/admin/components/ContentFieldInput.vue';
import type { FieldValue } from '@/admin/lib/content-fields';
import { useI18n } from '@/shared/i18n';
import type { ContentField, ContentFieldPreviews } from '@/shared/types';

defineProps<{
    fields: ContentField[];
    previews: ContentFieldPreviews;
    errors: Record<string, string | undefined>;
    disabled?: boolean;
}>();

const values = defineModel<Record<string, FieldValue>>({ required: true });

const { t } = useI18n();
</script>

<template>
    <UFormField
        v-for="field in fields"
        :key="field.key"
        :label="field.kind === 'toggle' ? undefined : t(field.label)"
        :name="`fields.${field.key}`"
        :required="field.required"
        :hint="field.required || field.kind === 'toggle' ? undefined : t('Optional')"
        :error="errors[`fields.${field.key}`]"
    >
        <ContentFieldInput
            :model-value="values[field.key] ?? null"
            :field
            :previews
            :disabled
            @update:model-value="(next: FieldValue) => (values[field.key] = next)"
        />
    </UFormField>
</template>
