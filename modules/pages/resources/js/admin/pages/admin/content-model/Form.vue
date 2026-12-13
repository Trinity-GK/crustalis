<script setup lang="ts">
// A content type defined in the admin: names, address, icon and fields (support/content_model.rs
// checks everything again). Its key is fixed once created, its address once it has items.
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import FieldDefinitions from '@modules/pages/resources/js/admin/components/FieldDefinitions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { CONTENT_ICONS } from '@modules/pages/resources/js/admin/lib/content-icons';
import {
    type EditableField,
    definition,
    editable,
    keyFrom,
    slug,
} from '@modules/pages/resources/js/admin/lib/field-definitions';
import { useSiteUrl } from '@/admin/lib/site';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import type { ContentModelChoices, ContentTypeDefinition } from '@/shared/types';

const props = defineProps<{
    contentModel: number | null;
    definition: ContentTypeDefinition | null;
    hasItems: boolean;
    choices: ContentModelChoices;
}>();

const { t } = useI18n();
const siteUrl = useSiteUrl();

const fields = ref<EditableField[]>((props.definition?.fields ?? []).map(editable));

const form = useForm(
    props.contentModel ? 'put' : 'post',
    props.contentModel ? `/admin/content-model/${props.contentModel}` : '/admin/content-model',
    {
        key: props.definition?.key ?? '',
        singular: props.definition?.singular ?? '',
        plural: props.definition?.plural ?? '',
        prefix: props.definition?.prefix ?? '',
        icon: (props.definition?.icon ?? CONTENT_ICONS[0]) as string,
    },
);
// Sent with the rest, in the shape the server stores (`definition`).
form.transform((data) => ({ ...data, fields: fields.value.map(definition) }));

// A new type's key and address follow its plural name until typed by hand.
function setPlural(plural: string): void {
    if (!props.contentModel && (form.key === '' || form.key === keyFrom(form.plural))) form.key = keyFrom(plural);
    if (!props.hasItems && (form.prefix === '' || form.prefix === slug(form.plural))) form.prefix = slug(plural);
    form.plural = plural;
}

const icons = CONTENT_ICONS.filter((icon) => props.choices.icons.includes(icon)).map((icon) => ({
    value: icon as string,
    label: icon.replace('i-lucide-', ''),
    icon,
}));

// Field errors arrive under `fields.…`, which the form's own data doesn't name.
const errors = computed(() => form.errors as Record<string, string | undefined>);

// The fields are kept outside the form, so their changes are tracked against what was last saved.
let savedFields = JSON.stringify(fields.value);
const fieldsChanged = () => JSON.stringify(fields.value) !== savedFields;

function submit(): void {
    form.submit({ preserveScroll: true, onSuccess: () => (savedFields = JSON.stringify(fields.value)) });
}

useUnsavedChanges(form, fieldsChanged);
</script>

<template>
    <PageMeta :title="contentModel ? t('Edit content type') : t('New content type')" />

    <form class="max-w-4xl space-y-5" @submit.prevent="submit">
        <div class="grid gap-4 sm:grid-cols-2">
            <UFormField :label="t('Plural name')" name="plural" required :error="form.errors.plural">
                <UInput
                    :model-value="form.plural"
                    class="w-full"
                    maxlength="60"
                    :placeholder="t('Events')"
                    @update:model-value="setPlural"
                />
            </UFormField>
            <UFormField :label="t('Singular name')" name="singular" required :error="form.errors.singular">
                <UInput v-model="form.singular" class="w-full" maxlength="60" :placeholder="t('Event')" />
            </UFormField>
            <UFormField
                :label="t('Key')"
                name="key"
                required
                :help="
                    contentModel
                        ? t('A type\'s key can\'t change.')
                        : t('Names its permissions and its items in the database.')
                "
                :error="form.errors.key"
            >
                <UInput v-model="form.key" class="w-full font-mono" maxlength="40" :disabled="contentModel !== null" />
            </UFormField>
            <UFormField
                :label="t('Address')"
                name="prefix"
                required
                :help="
                    hasItems
                        ? t('The address can\'t change while the type has items.')
                        : t('Items are at :url.', { url: siteUrl(`/${form.prefix || '…'}/…`) })
                "
                :error="form.errors.prefix"
            >
                <UInput v-model="form.prefix" class="w-full font-mono" maxlength="40" :disabled="hasItems" />
            </UFormField>
            <UFormField :label="t('Icon')" name="icon" :error="form.errors.icon">
                <USelectMenu v-model="form.icon" :items="icons" value-key="value" :icon="form.icon" class="w-full" />
            </UFormField>
        </div>

        <section>
            <h2 class="mb-1 text-sm font-semibold text-highlighted">{{ t('Fields') }}</h2>
            <p class="mb-3 text-sm text-muted">
                {{
                    t(
                        "Every item has a title, address, body and excerpt; these are the extra fields. Changing a field keeps what items already have, but values that no longer fit aren't shown.",
                    )
                }}
            </p>
            <p v-if="errors.fields" class="mb-2 text-sm text-error">{{ errors.fields }}</p>
            <FieldDefinitions v-model="fields" name="fields" :errors :types="choices.types" />
        </section>

        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save content type')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/content-model" />
        </div>
    </form>
</template>
