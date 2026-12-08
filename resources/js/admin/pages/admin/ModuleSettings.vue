<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import type { SettingField } from '@/shared/types';

// A module's settings, drawn from what it declares in Rust (Module::settings, see
// src/modules/settings.rs), which also checks every value when it's saved.
const props = defineProps<{
    module: { name: string; title: string };
    fields: SettingField[];
    values: Record<string, string | number | boolean | null>;
}>();

const { t } = useI18n();

const form = useForm({ values: { ...props.values } });

function error(key: string): string | undefined {
    return (form.errors as Record<string, string | undefined>)[`values.${key}`];
}

function set(key: string, value: string | number | boolean | null | undefined): void {
    form.values[key] = value ?? null;
}

function save(): void {
    form.put(`/admin/settings/modules/${props.module.name}`, { preserveScroll: true });
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="t('Settings: :name', { name: module.title })" />
    <form class="max-w-xl space-y-5" @submit.prevent="save">
        <template v-for="field in fields" :key="field.key">
            <UFormField
                v-if="field.kind === 'toggle'"
                :name="`values.${field.key}`"
                :help="field.help ?? undefined"
                :error="error(field.key)"
            >
                <USwitch
                    :model-value="form.values[field.key] as boolean"
                    @update:model-value="(value: boolean | null | undefined) => set(field.key, value)"
                    :label="field.label"
                />
            </UFormField>
            <UFormField
                v-else
                :label="field.label"
                :name="`values.${field.key}`"
                :help="field.help ?? undefined"
                :error="error(field.key)"
            >
                <UInput
                    v-if="field.kind === 'text'"
                    :model-value="form.values[field.key] as string"
                    @update:model-value="(value: string | null | undefined) => set(field.key, value)"
                    class="w-full"
                    :maxlength="field.max ?? undefined"
                />
                <UTextarea
                    v-else-if="field.kind === 'longText'"
                    :model-value="form.values[field.key] as string"
                    @update:model-value="(value: string | null | undefined) => set(field.key, value)"
                    class="w-full"
                    :rows="4"
                    :maxlength="field.max ?? undefined"
                />
                <UInputNumber
                    v-else-if="field.kind === 'number'"
                    :model-value="form.values[field.key] as number"
                    @update:model-value="(value: number | null | undefined) => set(field.key, value)"
                    class="w-48"
                    :min="field.min ?? undefined"
                    :max="field.max ?? undefined"
                />
                <USelect
                    v-else-if="field.kind === 'choice'"
                    :model-value="form.values[field.key] as string"
                    @update:model-value="(value: string | null | undefined) => set(field.key, value)"
                    :items="field.options"
                    class="w-full"
                />
            </UFormField>
        </template>
        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save settings')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/settings" />
        </div>
    </form>
</template>
