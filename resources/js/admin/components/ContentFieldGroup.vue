<script setup lang="ts">
// A group field in the entry form: a list of entries, each with the group's own fields (see
// ContentFields.vue). Errors come back as `fields.<group>.<entry>.<field>`; blank entries are
// dropped by the server, so "Add" never leaves the form unsavable.
import ContentFieldInput from '@/admin/components/ContentFieldInput.vue';
import { type FieldValue, type GroupEntry, emptyValue } from '@/admin/lib/content-fields';
import { useI18n } from '@/shared/i18n';
import type { ContentField, ContentFieldPreviews } from '@/shared/types';

const props = defineProps<{
    field: ContentField & { kind: 'group' };
    name: string;
    previews: ContentFieldPreviews;
    errors: Record<string, string | undefined>;
    disabled?: boolean;
}>();
const value = defineModel<FieldValue>({ required: true });

const { t } = useI18n();

const entries = (): GroupEntry[] => (Array.isArray(value.value) ? (value.value as GroupEntry[]) : []);

function blank(): GroupEntry {
    return Object.fromEntries(props.field.fields.map((sub) => [sub.key, emptyValue(sub)]));
}

function add(): void {
    value.value = [...entries(), blank()];
}

function remove(index: number): void {
    value.value = entries().filter((_, other) => other !== index);
}

function move(index: number, by: number): void {
    const list = [...entries()];
    const to = index + by;
    if (to < 0 || to >= list.length) return;
    list.splice(to, 0, ...list.splice(index, 1));
    value.value = list;
}

function set(index: number, key: string, next: FieldValue): void {
    value.value = entries().map((entry, other) => (other === index ? { ...entry, [key]: next } : entry));
}
</script>

<template>
    <div class="flex flex-col gap-3">
        <ol v-if="entries().length" class="flex flex-col gap-3">
            <li
                v-for="(entry, index) in entries()"
                :key="index"
                class="flex flex-col gap-3 rounded-md border border-default p-3"
            >
                <div class="flex items-center gap-1">
                    <span class="text-xs font-medium text-muted">{{ index + 1 }}</span>
                    <template v-if="!disabled">
                        <UButton
                            icon="i-lucide-arrow-up"
                            size="xs"
                            variant="ghost"
                            color="neutral"
                            class="ms-auto"
                            :disabled="index === 0"
                            :aria-label="t('Move earlier')"
                            @click="move(index, -1)"
                        />
                        <UButton
                            icon="i-lucide-arrow-down"
                            size="xs"
                            variant="ghost"
                            color="neutral"
                            :disabled="index === entries().length - 1"
                            :aria-label="t('Move later')"
                            @click="move(index, 1)"
                        />
                        <UButton
                            icon="i-lucide-x"
                            size="xs"
                            variant="ghost"
                            color="neutral"
                            :aria-label="t('Remove')"
                            @click="remove(index)"
                        />
                    </template>
                </div>
                <UFormField
                    v-for="sub in field.fields"
                    :key="sub.key"
                    :label="sub.kind === 'toggle' ? undefined : t(sub.label)"
                    :name="`${name}.${index}.${sub.key}`"
                    :required="sub.required"
                    :error="errors[`${name}.${index}.${sub.key}`]"
                >
                    <ContentFieldInput
                        :model-value="entry[sub.key] ?? null"
                        :field="sub"
                        :previews
                        :disabled
                        @update:model-value="(next: FieldValue) => set(index, sub.key, next)"
                    />
                </UFormField>
                <p v-if="errors[`${name}.${index}`]" class="text-sm text-error">{{ errors[`${name}.${index}`] }}</p>
            </li>
        </ol>
        <UButton
            v-if="!disabled && entries().length < field.max"
            icon="i-lucide-plus"
            variant="outline"
            color="neutral"
            class="self-start"
            :label="t('Add an entry')"
            @click="add()"
        />
    </div>
</template>
