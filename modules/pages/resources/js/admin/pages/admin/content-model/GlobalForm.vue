<script setup lang="ts">
// A global's definition: its name, key and fields (support/globals.rs checks everything again).
// Its values are filled in under Admin → Globals.
import { useForm } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import FieldDefinitions from '@modules/pages/resources/js/admin/components/FieldDefinitions.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import {
    type EditableField,
    definition,
    editable,
    keyFrom,
} from '@modules/pages/resources/js/admin/lib/field-definitions';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import type { GlobalDefinition } from '@/shared/types';

const props = defineProps<{
    global: number | null;
    definition: GlobalDefinition | null;
    types: Array<[string, string]>;
}>();

const { t } = useI18n();

const fields = ref<EditableField[]>((props.definition?.fields ?? []).map(editable));

const form = useForm(
    props.global ? 'put' : 'post',
    props.global ? `/admin/content-model/globals/${props.global}` : '/admin/content-model/globals',
    {
        key: props.definition?.key ?? '',
        name: props.definition?.name ?? '',
    },
);
form.transform((data) => ({ ...data, fields: fields.value.map(definition) }));

// A new global's key follows its name until typed by hand.
function setName(name: string): void {
    if (!props.global && (form.key === '' || form.key === keyFrom(form.name))) form.key = keyFrom(name);
    form.name = name;
}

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
    <PageMeta :title="global ? t('Edit global') : t('New global')" />

    <form class="max-w-4xl space-y-5" @submit.prevent="submit">
        <div class="grid gap-4 sm:grid-cols-2">
            <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
                <UInput
                    :model-value="form.name"
                    class="w-full"
                    maxlength="60"
                    :placeholder="t('Company details')"
                    @update:model-value="setName"
                />
            </UFormField>
            <UFormField
                :label="t('Key')"
                name="key"
                required
                :help="
                    global
                        ? t('A global\'s key can\'t change.')
                        : t('Templates read it as modules.pages.globals.key.field.')
                "
                :error="form.errors.key"
            >
                <UInput v-model="form.key" class="w-full font-mono" maxlength="40" :disabled="global !== null" />
            </UFormField>
        </div>

        <section>
            <h2 class="mb-1 text-sm font-semibold text-highlighted">{{ t('Fields') }}</h2>
            <p class="mb-3 text-sm text-muted">
                {{
                    t(
                        "Changing a field keeps the values already filled in, but values that no longer fit aren't shown.",
                    )
                }}
            </p>
            <p v-if="errors.fields" class="mb-2 text-sm text-error">{{ errors.fields }}</p>
            <FieldDefinitions v-model="fields" name="fields" :errors :types />
        </section>

        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save global')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/content-model" />
        </div>
    </form>
</template>
