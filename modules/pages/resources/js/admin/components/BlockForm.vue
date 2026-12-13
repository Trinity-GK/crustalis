<script setup lang="ts">
// The form for one block in the visual editor, built from the block's type (src/support/blocks.rs):
// fields, a gallery's images, or the fence's text for a block that describes no form.
import { ref, watch } from 'vue';
import MediaPicker from '@/admin/components/MediaPicker.vue';
import {
    type GalleryImage,
    readButton,
    readFields,
    readImages,
    writeButton,
    writeFields,
    writeImages,
} from '@modules/pages/resources/js/admin/lib/blocks';
import { useI18n } from '@/shared/i18n';
import type { BlockType, MediaItem } from '@/shared/types';

const open = defineModel<boolean>('open', { required: true });
const props = defineProps<{ type: BlockType; source: string }>();
const emit = defineEmits<{ save: [source: string] }>();

const { t } = useI18n();

const values = ref<Record<string, string>>({});
const buttons = ref<Record<string, { label: string; href: string }>>({});
const images = ref<GalleryImage[]>([]);
const text = ref('');

watch(
    open,
    (isOpen) => {
        if (!isOpen) return;
        values.value = readFields(props.source);
        buttons.value = Object.fromEntries(
            props.type.fields
                .filter((field) => field.input === 'button')
                .map((field) => [field.key, readButton(values.value[field.key] ?? '')]),
        );
        images.value = readImages(props.source);
        text.value = props.source;
    },
    { immediate: true },
);

const picking = ref<string | null>(null);

function choose(item: MediaItem): void {
    if (picking.value === null) return;
    if (picking.value === '') images.value.push({ src: item.urls.large, caption: item.alt ?? '' });
    else values.value[picking.value] = item.urls.large;
    picking.value = null;
}

function save(): void {
    if (props.type.images) {
        emit('save', writeImages(images.value));
    } else if (props.type.fields.length > 0) {
        for (const [key, button] of Object.entries(buttons.value))
            values.value[key] = writeButton(button.label, button.href);
        emit('save', writeFields(props.type, values.value));
    } else {
        emit('save', text.value);
    }
    open.value = false;
}

function move(index: number, by: number): void {
    const [image] = images.value.splice(index, 1);
    images.value.splice(index + by, 0, image);
}
</script>

<template>
    <UModal v-model:open="open" :title="t(type.label)" :ui="{ content: 'sm:max-w-xl' }">
        <template #body>
            <form id="block-form" class="space-y-4" @submit.prevent="save">
                <template v-if="type.images">
                    <div
                        v-for="(image, index) in images"
                        :key="index"
                        class="flex items-start gap-3 rounded-md border border-default p-2"
                    >
                        <img :src="image.src" alt="" class="size-16 shrink-0 rounded object-cover" />
                        <UInput
                            v-model="image.caption"
                            :placeholder="t('Caption')"
                            :aria-label="t('Caption')"
                            class="flex-1"
                        />
                        <UButton
                            icon="i-lucide-arrow-up"
                            color="neutral"
                            variant="ghost"
                            :aria-label="t('Move up')"
                            :disabled="index === 0"
                            @click="move(index, -1)"
                        />
                        <UButton
                            icon="i-lucide-arrow-down"
                            color="neutral"
                            variant="ghost"
                            :aria-label="t('Move down')"
                            :disabled="index === images.length - 1"
                            @click="move(index, 1)"
                        />
                        <UButton
                            icon="i-lucide-x"
                            color="neutral"
                            variant="ghost"
                            :aria-label="t('Remove')"
                            @click="images.splice(index, 1)"
                        />
                    </div>
                    <UButton :label="t('Add image')" icon="i-lucide-image-plus" variant="soft" @click="picking = ''" />
                </template>

                <template v-else-if="type.fields.length > 0">
                    <UFormField
                        v-for="field in type.fields"
                        :key="field.key"
                        :label="t(field.label)"
                        :help="field.help ? t(field.help) : undefined"
                    >
                        <div v-if="field.input === 'button'" class="grid gap-2 sm:grid-cols-2">
                            <UInput
                                v-model="buttons[field.key].label"
                                :placeholder="t('Label')"
                                :aria-label="t('Label')"
                            />
                            <UInput
                                v-model="buttons[field.key].href"
                                placeholder="/contact"
                                :aria-label="t('Address')"
                            />
                        </div>
                        <div v-else-if="field.input === 'image'" class="flex items-center gap-2">
                            <img
                                v-if="values[field.key]"
                                :src="values[field.key]"
                                alt=""
                                class="size-10 rounded object-cover"
                            />
                            <UInput v-model="values[field.key]" class="flex-1" />
                            <UButton :label="t('Choose')" color="neutral" variant="soft" @click="picking = field.key" />
                        </div>
                        <UTextarea
                            v-else-if="field.input === 'long'"
                            v-model="values[field.key]"
                            autoresize
                            :rows="2"
                            class="w-full"
                        />
                        <UInput
                            v-else
                            v-model="values[field.key]"
                            :type="field.input === 'url' ? 'url' : 'text'"
                            class="w-full"
                        />
                    </UFormField>
                </template>

                <UFormField v-else :label="t('Block text')">
                    <UTextarea v-model="text" autoresize :rows="4" class="w-full font-mono" />
                </UFormField>
            </form>

            <MediaPicker
                :open="picking !== null"
                :title="t('Choose an image')"
                images-only
                @update:open="(value) => !value && (picking = null)"
                @choose="choose"
            />
        </template>

        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="ghost" @click="open = false" />
                <UButton :label="t('Done')" type="submit" form="block-form" />
            </div>
        </template>
    </UModal>
</template>
