<script setup lang="ts">
// The fields of a type defined in the admin (content-model/Form.vue), or of one of its groups
// (`nested`, where groups aren't offered: they don't nest). Errors come back under `name`, as
// `fields.2.max` or `fields.4.fields.0.key`.
import { computed } from 'vue';
import {
    type EditableField,
    FIELD_KINDS,
    blankField,
    keyFrom,
    switchKind,
} from '@modules/pages/resources/js/admin/lib/field-definitions';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{
    name: string;
    errors: Record<string, string | undefined>;
    /** `(key, plural)` of the types a reference may point to. */
    types: Array<[string, string]>;
    nested?: boolean;
}>();
const fields = defineModel<EditableField[]>({ required: true });

const { t } = useI18n();

const KIND_LABELS: Record<string, string> = {
    text: 'Text',
    long_text: 'Long text',
    markdown: 'Markdown',
    number: 'Number',
    toggle: 'Yes or no',
    date: 'Date',
    date_time: 'Date and time',
    choice: 'Choice',
    media: 'Files from the library',
    reference: 'Other items',
    link: 'Link',
    colour: 'Colour',
    location: 'Place on a map',
    phone: 'Phone number',
    money: 'Money',
    address: 'Postal address',
    hours: 'Opening hours',
    group: 'Repeating group',
};

const kinds = computed(() =>
    FIELD_KINDS.filter((kind) => !(props.nested && kind === 'group')).map((kind) => ({
        value: kind as string,
        label: t(KIND_LABELS[kind] ?? kind),
    })),
);
const typeItems = computed(() => props.types.map(([value, label]) => ({ value, label: t(label) })));

const error = (index: number, setting: string) => props.errors[`${props.name}.${index}.${setting}`];

function set(index: number, next: Partial<EditableField>): void {
    fields.value = fields.value.map((field, other) => (other === index ? { ...field, ...next } : field));
}

function setLabel(index: number, label: string): void {
    const field = fields.value[index];
    // The key follows the label until it's typed by hand.
    const follows = field !== undefined && (field.key === '' || field.key === keyFrom(field.label));
    set(index, follows ? { label, key: keyFrom(label) } : { label });
}

function move(index: number, by: number): void {
    const to = index + by;
    if (to < 0 || to >= fields.value.length) return;
    const list = [...fields.value];
    list.splice(to, 0, ...list.splice(index, 1));
    fields.value = list;
}
</script>

<template>
    <div class="flex flex-col gap-3">
        <div
            v-for="(field, index) in fields"
            :key="index"
            class="flex flex-col gap-3 rounded-md border border-default p-3"
        >
            <div class="grid gap-3 sm:grid-cols-[1fr_1fr_12rem_auto]">
                <UFormField
                    :label="t('Label')"
                    :name="`${name}.${index}.label`"
                    required
                    :error="error(index, 'label')"
                >
                    <UInput
                        :model-value="field.label"
                        class="w-full"
                        maxlength="80"
                        @update:model-value="(label: string) => setLabel(index, label)"
                    />
                </UFormField>
                <UFormField :label="t('Key')" :name="`${name}.${index}.key`" required :error="error(index, 'key')">
                    <UInput
                        :model-value="field.key"
                        class="w-full font-mono"
                        maxlength="40"
                        @update:model-value="(key: string) => set(index, { key })"
                    />
                </UFormField>
                <UFormField :label="t('Kind')" :name="`${name}.${index}.kind`" :error="error(index, 'kind')">
                    <USelect
                        :model-value="field.kind"
                        :items="kinds"
                        class="w-full"
                        @update:model-value="(kind: string) => (fields[index] = switchKind(field, kind))"
                    />
                </UFormField>
                <div class="flex items-end gap-0.5 pb-1">
                    <UButton
                        icon="i-lucide-arrow-up"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        :disabled="index === 0"
                        :aria-label="t('Move earlier')"
                        @click="move(index, -1)"
                    />
                    <UButton
                        icon="i-lucide-arrow-down"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        :disabled="index === fields.length - 1"
                        :aria-label="t('Move later')"
                        @click="move(index, 1)"
                    />
                    <UButton
                        icon="i-lucide-x"
                        size="xs"
                        variant="ghost"
                        color="neutral"
                        :aria-label="t('Remove')"
                        @click="fields = fields.filter((_, other) => other !== index)"
                    />
                </div>
            </div>

            <div class="flex flex-wrap items-end gap-4">
                <UFormField
                    v-if="field.kind === 'number'"
                    :label="t('Lowest')"
                    :name="`${name}.${index}.min`"
                    :error="error(index, 'min')"
                >
                    <UInputNumber
                        :model-value="field.min"
                        class="w-36"
                        @update:model-value="(min: number | null | undefined) => set(index, { min: min ?? 0 })"
                    />
                </UFormField>
                <UFormField
                    v-if="['text', 'long_text', 'markdown', 'number', 'group'].includes(field.kind)"
                    :label="
                        field.kind === 'number'
                            ? t('Highest')
                            : field.kind === 'group'
                              ? t('Most entries')
                              : t('Most characters')
                    "
                    :name="`${name}.${index}.max`"
                    :error="error(index, 'max')"
                >
                    <UInputNumber
                        :model-value="field.max"
                        class="w-36"
                        :min="field.kind === 'number' ? undefined : 1"
                        @update:model-value="(max: number | null | undefined) => set(index, { max: max ?? 1 })"
                    />
                </UFormField>
                <USwitch
                    v-if="field.kind === 'media' || field.kind === 'reference'"
                    :model-value="field.many"
                    :label="t('Several')"
                    @update:model-value="(many: boolean) => set(index, { many })"
                />
                <USwitch
                    :model-value="field.required"
                    :label="field.kind === 'group' ? t('At least one entry') : t('Required')"
                    @update:model-value="(required: boolean) => set(index, { required })"
                />
            </div>

            <UFormField
                v-if="field.kind === 'choice'"
                :label="t('Options')"
                :name="`${name}.${index}.options`"
                :help="t('One per line, as value: Label. A line without a value gets one from its label.')"
                :error="error(index, 'options')"
            >
                <UTextarea
                    :model-value="field.optionsText"
                    class="w-full font-mono"
                    :rows="3"
                    @update:model-value="(optionsText: string) => set(index, { optionsText })"
                />
            </UFormField>
            <UFormField
                v-if="field.kind === 'reference'"
                :label="t('Items of')"
                :name="`${name}.${index}.types`"
                :help="t('Leave empty for items of any type.')"
                :error="error(index, 'types')"
            >
                <USelectMenu
                    :model-value="field.types"
                    :items="typeItems"
                    value-key="value"
                    multiple
                    class="w-full max-w-md"
                    @update:model-value="(types: string[]) => set(index, { types })"
                />
            </UFormField>
            <div v-if="field.kind === 'group'" class="border-s-2 border-default ps-3">
                <p class="mb-2 text-sm font-medium">{{ t('Fields of each entry') }}</p>
                <p v-if="error(index, 'fields')" class="mb-2 text-sm text-error">{{ error(index, 'fields') }}</p>
                <FieldDefinitions
                    :model-value="field.fields"
                    :name="`${name}.${index}.fields`"
                    :errors
                    :types
                    nested
                    @update:model-value="(inner: EditableField[]) => set(index, { fields: inner })"
                />
            </div>
        </div>

        <UButton
            icon="i-lucide-plus"
            variant="outline"
            color="neutral"
            class="self-start"
            :label="nested ? t('Add a field to the group') : t('Add a field')"
            @click="fields = [...fields, blankField()]"
        />
    </div>
</template>
