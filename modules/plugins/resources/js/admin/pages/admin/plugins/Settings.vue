<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import ModuleFields from '@/admin/components/ModuleFields.vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import { useUnsavedChanges } from '@/admin/lib/unsaved';
import { useI18n } from '@/shared/i18n';
import type { SettingField } from '@/shared/types';

// A plugin's settings on this site, drawn from its plugin.json and checked on the server like a
// module's (modules/plugins/src/admin/plugin_settings.rs).
const props = defineProps<{
    plugin: { id: number; name: string; enabled: boolean };
    fields: SettingField[];
    values: Record<string, string | number | boolean | null>;
}>();

const { t } = useI18n();
const form = useForm({ values: { ...props.values } });

function save(): void {
    form.put(`/admin/plugins/${props.plugin.id}/settings`, { preserveScroll: true });
}

useUnsavedChanges(form);
</script>

<template>
    <PageMeta :title="t('Settings: :name', { name: plugin.name })" />
    <UAlert
        v-if="!plugin.enabled"
        class="mb-5 max-w-xl"
        color="neutral"
        variant="subtle"
        icon="i-lucide-power-off"
        :title="t('Off for this site: these settings apply once it is switched on.')"
    />
    <form class="max-w-xl space-y-5" @submit.prevent="save">
        <ModuleFields v-model="form.values" :fields="fields" prefix="values" :errors="form.errors" />
        <div class="flex gap-2">
            <UButton type="submit" :label="t('Save settings')" :loading="form.processing" />
            <UButton :label="t('Back')" color="neutral" variant="outline" :to="`/admin/plugins/${plugin.id}`" />
        </div>
    </form>
</template>
