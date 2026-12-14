<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import ModuleFields from '@/admin/components/ModuleFields.vue';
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

function save(): void {
    form.put(`/admin/settings/modules/${props.module.name}`, { preserveScroll: true });
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="t('Settings: :name', { name: module.title })" />
    <form class="max-w-xl space-y-5" @submit.prevent="save">
        <ModuleFields v-model="form.values" :fields="fields" prefix="values" :errors="form.errors" />
        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save settings')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" to="/admin/settings" />
        </div>
    </form>
</template>
