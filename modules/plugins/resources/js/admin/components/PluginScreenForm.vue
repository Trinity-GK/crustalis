<script setup lang="ts">
import { useForm } from '@inertiajs/vue3';
import { useI18n } from '@/shared/i18n';
import type { PluginScreenField } from '@/shared/types';

// A form on a plugin's screen. Its values go to the plugin as a JSON object by key, and the
// plugin's answer redirects or puts a message under each field it didn't accept.
const props = defineProps<{ action: string; submit: string; fields: PluginScreenField[]; base: string }>();

const { t } = useI18n();
const form = useForm<Record<string, string | number | boolean | null>>(
    Object.fromEntries(props.fields.map((field) => [field.key, field.value ?? (field.kind === 'toggle' ? false : '')])),
);

function inputType(kind: string): string {
    return { number: 'number', date: 'date', datetime: 'datetime-local' }[kind] ?? 'text';
}

function send(): void {
    form.post(props.base + props.action, { preserveScroll: true, onSuccess: () => form.reset() });
}
</script>

<template>
    <form class="max-w-xl space-y-4" @submit.prevent="send">
        <UFormField
            v-for="field in fields"
            :key="field.key"
            :label="field.label"
            :help="field.help ?? undefined"
            :required="field.required"
            :error="form.errors[field.key]"
        >
            <UTextarea v-if="field.kind === 'long_text'" v-model="form[field.key] as string" :rows="4" class="w-full" />
            <USwitch v-else-if="field.kind === 'toggle'" v-model="form[field.key] as boolean" />
            <USelect
                v-else-if="field.kind === 'choice'"
                v-model="form[field.key] as string"
                :items="field.options.map((option) => ({ label: option.label, value: option.value }))"
                class="w-full"
            />
            <UInput v-else v-model="form[field.key] as string" :type="inputType(field.kind)" class="w-full" />
        </UFormField>
        <UButton type="submit" :label="submit" :loading="form.processing" />
        <p v-if="form.hasErrors && !fields.some((field) => form.errors[field.key])" class="text-sm text-error">
            {{ t('Check the form and try again.') }}
        </p>
    </form>
</template>
