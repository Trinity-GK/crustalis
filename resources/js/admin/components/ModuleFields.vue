<script setup lang="ts">
import type { SettingField } from '@/shared/types';

type FieldValue = string | number | boolean | null;

// Fields a module declares in Rust (module settings and page fields, see src/modules/settings.rs),
// drawn by kind. `prefix` is where the server keys their errors, such as `values` or `fields.reviews`.
const props = defineProps<{
    fields: SettingField[];
    prefix: string;
    errors: Record<string, string | undefined>;
}>();

const values = defineModel<Record<string, FieldValue>>({ required: true });

function error(key: string): string | undefined {
    return props.errors[`${props.prefix}.${key}`];
}

function set(key: string, value: FieldValue | undefined): void {
    values.value[key] = value ?? null;
}
</script>

<template>
    <template v-for="field in fields" :key="field.key">
        <UFormField
            v-if="field.kind === 'toggle'"
            :name="`${prefix}.${field.key}`"
            :help="field.help ?? undefined"
            :error="error(field.key)"
        >
            <USwitch
                :model-value="values[field.key] as boolean"
                @update:model-value="(value: boolean | null | undefined) => set(field.key, value)"
                :label="field.label"
            />
        </UFormField>
        <UFormField
            v-else
            :label="field.label"
            :name="`${prefix}.${field.key}`"
            :help="field.help ?? undefined"
            :error="error(field.key)"
        >
            <UInput
                v-if="field.kind === 'text'"
                :model-value="values[field.key] as string"
                @update:model-value="(value: string | null | undefined) => set(field.key, value)"
                class="w-full"
                :maxlength="field.max ?? undefined"
            />
            <UTextarea
                v-else-if="field.kind === 'longText'"
                :model-value="values[field.key] as string"
                @update:model-value="(value: string | null | undefined) => set(field.key, value)"
                class="w-full"
                :rows="4"
                :maxlength="field.max ?? undefined"
            />
            <UInputNumber
                v-else-if="field.kind === 'number'"
                :model-value="values[field.key] as number"
                @update:model-value="(value: number | null | undefined) => set(field.key, value)"
                class="w-48"
                :min="field.min ?? undefined"
                :max="field.max ?? undefined"
            />
            <USelect
                v-else-if="field.kind === 'choice'"
                :model-value="values[field.key] as string"
                @update:model-value="(value: string | null | undefined) => set(field.key, value)"
                :items="field.options"
                class="w-full"
            />
        </UFormField>
    </template>
</template>
