<script setup lang="ts">
import { slug as slugFrom } from '@modules/pages/resources/js/admin/lib/field-definitions';
import { useForm } from '@inertiajs/vue3';
import { computed } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { Form, FormField, FormFieldKind } from '@/shared/types';

const props = defineProps<{ form: Form | null; fields: FormField[] }>();

const { t } = useI18n();

type EditableField = Omit<FormField, 'help' | 'options'> & { help: string; options: string };

function editable(field: FormField): EditableField {
    return { ...field, help: field.help ?? '', options: field.options.join('\n') };
}

// Precognition checks the name and slug as they lose focus; the fields are checked on save
// (modules/forms/src/admin.rs), with errors keyed `fields.<n>.<what>`.
const form = useForm(
    props.form ? 'put' : 'post',
    props.form ? route('forms.admin.update', { form: props.form.id }) : route('forms.admin.store'),
    {
        name: props.form?.name ?? '',
        slug: props.form?.slug ?? '',
        fields: props.fields.map(editable),
        success_message: props.form?.success_message ?? '',
        notify: props.form?.notify ?? '',
    },
);

// A new form's slug follows its name until typed by hand.
function setName(name: string): void {
    if (!props.form && (form.slug === '' || form.slug === slugFrom(form.name))) form.slug = slugFrom(name);
    form.name = name;
}

const kinds = computed<{ label: string; value: FormFieldKind }[]>(() => [
    { label: t('Text'), value: 'text' },
    { label: t('Email'), value: 'email' },
    { label: t('Long text'), value: 'longText' },
    { label: t('Number'), value: 'number' },
    { label: t('Choice'), value: 'choice' },
    { label: t('Checkbox'), value: 'checkbox' },
]);

function error(path: string): string | undefined {
    return (form.errors as Record<string, string | undefined>)[path];
}

function add(): void {
    form.fields.push({ key: '', label: '', kind: 'text', required: false, help: '', options: '' });
}

function move(index: number, by: number): void {
    const [field] = form.fields.splice(index, 1);
    form.fields.splice(index + by, 0, field!);
}

function save(): void {
    form.transform((data) => ({
        ...data,
        fields: data.fields.map((field) => ({
            ...field,
            help: field.help || null,
            options: field.kind === 'choice' ? field.options.split('\n') : [],
        })),
    })).submit({ preserveScroll: true });
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="props.form ? t('Edit form') : t('New form')" />
    <form class="max-w-3xl space-y-5" novalidate @submit.prevent="save">
        <UFormField :label="t('Name')" name="name" required :error="form.errors.name">
            <UInput
                :model-value="form.name"
                class="w-full"
                maxlength="120"
                @update:model-value="setName"
                @blur="form.validate('name')"
            />
        </UFormField>
        <UFormField
            :label="t('Slug')"
            name="slug"
            required
            :help="t('The form lives at /forms/:slug. Put it on a page with a form block.', { slug: form.slug || '…' })"
            :error="form.errors.slug"
        >
            <UInput v-model="form.slug" class="w-full" maxlength="120" @blur="form.validate('slug')" />
        </UFormField>

        <section class="space-y-3">
            <h2 class="font-semibold">{{ t('Fields') }}</h2>
            <p v-if="error('fields')" class="text-sm text-error">{{ error('fields') }}</p>
            <UCard v-for="(field, index) in form.fields" :key="index">
                <div class="grid gap-4 sm:grid-cols-2">
                    <UFormField
                        :label="t('Label')"
                        :name="`fields.${index}.label`"
                        required
                        :error="error(`fields.${index}.label`)"
                    >
                        <UInput v-model="field.label" class="w-full" maxlength="120" />
                    </UFormField>
                    <UFormField
                        :label="t('Kind')"
                        :name="`fields.${index}.kind`"
                        :error="error(`fields.${index}.kind`)"
                    >
                        <USelect v-model="field.kind" :items="kinds" class="w-full" />
                    </UFormField>
                    <UFormField
                        :label="t('Help')"
                        :hint="t('Optional')"
                        :name="`fields.${index}.help`"
                        :error="error(`fields.${index}.help`)"
                        class="sm:col-span-2"
                    >
                        <UInput v-model="field.help" class="w-full" maxlength="255" />
                    </UFormField>
                    <UFormField
                        v-if="field.kind === 'choice'"
                        :label="t('Options')"
                        :help="t('One per line.')"
                        :name="`fields.${index}.options`"
                        :error="error(`fields.${index}.options`)"
                        class="sm:col-span-2"
                    >
                        <UTextarea v-model="field.options" class="w-full" :rows="4" />
                    </UFormField>
                </div>
                <div class="mt-4 flex flex-wrap items-center gap-2">
                    <USwitch v-model="field.required" :label="t('Required')" />
                    <span class="flex-1" />
                    <UButton
                        icon="i-lucide-arrow-up"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        :aria-label="t('Move up')"
                        :disabled="index === 0"
                        @click="move(index, -1)"
                    />
                    <UButton
                        icon="i-lucide-arrow-down"
                        color="neutral"
                        variant="ghost"
                        size="sm"
                        :aria-label="t('Move down')"
                        :disabled="index === form.fields.length - 1"
                        @click="move(index, 1)"
                    />
                    <UButton
                        icon="i-lucide-trash-2"
                        color="error"
                        variant="ghost"
                        size="sm"
                        :aria-label="t('Remove field')"
                        @click="form.fields.splice(index, 1)"
                    />
                </div>
            </UCard>
            <UButton :label="t('Add field')" icon="i-lucide-plus" color="neutral" variant="outline" @click="add" />
        </section>

        <UFormField :label="t('Success message')" name="success_message" required :error="form.errors.success_message">
            <UTextarea v-model="form.success_message" class="w-full" :rows="3" maxlength="1000" />
        </UFormField>
        <UFormField
            :label="t('Notify')"
            name="notify"
            :hint="t('Optional')"
            :help="t('Email addresses each submission is sent to, separated by commas.')"
            :error="form.errors.notify"
        >
            <UInput v-model="form.notify" class="w-full" maxlength="1000" />
        </UFormField>
        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" :to="route('forms.admin.index')" />
        </div>
    </form>
</template>
