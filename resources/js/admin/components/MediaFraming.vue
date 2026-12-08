<script setup lang="ts">
// The focal point and crop of a media-library image. Shown on the stored large copy (never a blob:
// URL, which the admin CSP forbids); values are percentages of the whole image, and the server clamps
// them again. The crop is drawn by dragging, optionally held to an aspect ratio.
import { router } from '@inertiajs/vue3';
import { computed, ref } from 'vue';
import type { MediaItem } from '@/shared/types';
import { useI18n } from '@/shared/i18n';

const props = defineProps<{ item: MediaItem }>();

const { t } = useI18n();
const open = ref(false);
const mode = ref<'focus' | 'crop'>('focus');
const focal = ref<{ x: number; y: number } | null>(null);
const crop = ref<{ x: number; y: number; width: number; height: number } | null>(null);
const aspect = ref('free');
const saving = ref(false);
const frame = ref<HTMLElement>();
let start: { x: number; y: number } | null = null;

const aspects = computed(() => [
    { label: t('Free'), value: 'free' },
    ...['1:1', '4:3', '3:2', '16:9', '3:4', '2:3', '9:16'].map((value) => ({ label: value, value })),
]);

function load(): void {
    const item = props.item;
    focal.value = item.focal_x !== null && item.focal_y !== null ? { x: item.focal_x, y: item.focal_y } : null;
    crop.value =
        item.crop_x !== null && item.crop_y !== null && item.crop_width !== null && item.crop_height !== null
            ? { x: item.crop_x, y: item.crop_y, width: item.crop_width, height: item.crop_height }
            : null;
    aspect.value = item.crop_aspect ?? 'free';
    mode.value = 'focus';
}

const clamp = (value: number, min = 0, max = 100) => Math.min(max, Math.max(min, value));
const round = (value: number) => Math.round(value * 100) / 100;

function point(event: PointerEvent): { x: number; y: number } {
    const box = frame.value!.getBoundingClientRect();
    return {
        x: clamp(((event.clientX - box.left) / box.width) * 100),
        y: clamp(((event.clientY - box.top) / box.height) * 100),
    };
}

/** The ratio as height-percent per width-percent of this image, or null for a free crop. */
function ratio(): number | null {
    if (aspect.value === 'free') return null;
    const [w, h] = aspect.value.split(':').map(Number);
    return (h / w) * (props.item.width / props.item.height);
}

function down(event: PointerEvent): void {
    const at = point(event);
    if (mode.value === 'focus') {
        focal.value = { x: round(at.x), y: round(at.y) };
        return;
    }
    start = at;
    crop.value = { x: at.x, y: at.y, width: 0, height: 0 };
    frame.value!.setPointerCapture(event.pointerId);
}

function move(event: PointerEvent): void {
    if (!start || mode.value !== 'crop') return;
    const at = point(event);
    let width = Math.abs(at.x - start.x);
    let height = Math.abs(at.y - start.y);
    const fixed = ratio();
    if (fixed) {
        height = width * fixed;
        const room = at.y < start.y ? start.y : 100 - start.y;
        if (height > room) {
            height = room;
            width = height / fixed;
        }
    }
    const x = at.x < start.x ? start.x - width : start.x;
    const y = at.y < start.y ? start.y - height : start.y;
    crop.value = { x: round(clamp(x)), y: round(clamp(y)), width: round(width), height: round(height) };
}

function up(): void {
    start = null;
    if (crop.value && (crop.value.width < 1 || crop.value.height < 1)) crop.value = null;
}

function save(): void {
    saving.value = true;
    router.put(
        `/admin/media/${props.item.id}/framing`,
        {
            focal_x: focal.value?.x ?? null,
            focal_y: focal.value?.y ?? null,
            crop_x: crop.value?.x ?? null,
            crop_y: crop.value?.y ?? null,
            crop_width: crop.value?.width ?? null,
            crop_height: crop.value?.height ?? null,
            crop_aspect: crop.value && aspect.value !== 'free' ? aspect.value : null,
        },
        {
            preserveScroll: true,
            onSuccess: () => (open.value = false),
            onFinish: () => (saving.value = false),
        },
    );
}
</script>

<template>
    <UModal
        v-model:open="open"
        :title="t('Focal point and crop')"
        :description="
            t('Click the image to set what should stay in view, or drag to crop it. The original file is kept.')
        "
        :ui="{ content: 'sm:max-w-3xl' }"
        @update:open="(value: boolean) => value && load()"
    >
        <UButton :label="t('Framing')" icon="i-lucide-crop" size="xs" color="neutral" variant="ghost" />
        <template #body>
            <div class="mb-3 flex flex-wrap items-center gap-2">
                <UButton
                    :label="t('Focal point')"
                    icon="i-lucide-crosshair"
                    size="sm"
                    :variant="mode === 'focus' ? 'solid' : 'outline'"
                    @click="mode = 'focus'"
                />
                <UButton
                    :label="t('Crop')"
                    icon="i-lucide-crop"
                    size="sm"
                    :variant="mode === 'crop' ? 'solid' : 'outline'"
                    @click="mode = 'crop'"
                />
                <USelect v-model="aspect" :items="aspects" size="sm" class="w-28" :aria-label="t('Aspect ratio')" />
                <UButton
                    :label="t('Clear crop')"
                    size="sm"
                    color="neutral"
                    variant="ghost"
                    :disabled="!crop"
                    @click="crop = null"
                />
                <UButton
                    :label="t('Clear focal point')"
                    size="sm"
                    color="neutral"
                    variant="ghost"
                    :disabled="!focal"
                    @click="focal = null"
                />
            </div>
            <div
                ref="frame"
                class="relative mx-auto w-fit touch-none select-none"
                :class="mode === 'crop' ? 'cursor-crosshair' : 'cursor-pointer'"
                data-testid="framing-image"
                @pointerdown.prevent="down"
                @pointermove="move"
                @pointerup="up"
            >
                <img
                    :src="item.urls.large"
                    :alt="item.alt ?? ''"
                    :width="item.width"
                    :height="item.height"
                    class="block max-h-[60vh] w-auto max-w-full"
                    draggable="false"
                />
                <div
                    v-if="crop"
                    class="pointer-events-none absolute border-2 border-white shadow-[0_0_0_9999px_rgba(0,0,0,0.5)]"
                    :style="{
                        left: `${crop.x}%`,
                        top: `${crop.y}%`,
                        width: `${crop.width}%`,
                        height: `${crop.height}%`,
                    }"
                />
                <div
                    v-if="focal"
                    class="pointer-events-none absolute size-5 -translate-x-1/2 -translate-y-1/2 rounded-full border-2 border-white bg-primary/70 ring-2 ring-black/40"
                    :style="{ left: `${focal.x}%`, top: `${focal.y}%` }"
                />
            </div>
            <p class="mt-2 text-xs text-muted">
                <template v-if="focal">{{
                    t('Focal point: :x% across, :y% down', { x: focal.x, y: focal.y })
                }}</template>
                <template v-else>{{ t('No focal point: the centre is used.') }}</template>
            </p>
        </template>
        <template #footer>
            <div class="flex w-full justify-end gap-2">
                <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="open = false" />
                <UButton :label="t('Save')" :loading="saving" @click="save" />
            </div>
        </template>
    </UModal>
</template>
