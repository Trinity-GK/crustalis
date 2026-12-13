<script setup lang="ts">
// A location field on its item's page (the pages module's TypeFields.vue hands it here): the
// place's name and address, and a map of it once it's in view.
import { usePage } from '@inertiajs/vue3';
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import type { ShownField } from '@/shared/types';
import { type Tiles, canDraw, draw, host } from '../../map';

const props = defineProps<{ field: ShownField }>();

const page = usePage();
const { t, locale } = useI18n();
const place = computed(() => props.field.value as { name?: string; address?: string; lat: number; lng: number });
const tiles = computed(() => page.props.modules.maps as Tiles | undefined);
const canvas = ref<HTMLElement>();
const asked = ref(false);
let observer: IntersectionObserver | undefined;

function show(): void {
    if (!canvas.value || !canDraw(tiles.value)) return;
    const { name, address, lat, lng } = place.value;
    void draw(canvas.value, tiles.value, [{ name: name ?? address ?? t('Place'), address, lat, lng }], {
        lang: locale.value,
    });
}

function ask(): void {
    asked.value = true;
    void nextTick(show);
}

onMounted(() => {
    if (!canDraw(tiles.value) || tiles.value.askFirst || !canvas.value) return;
    observer = new IntersectionObserver(
        (entries) => {
            if (!entries.some((entry) => entry.isIntersecting)) return;
            observer?.disconnect();
            show();
        },
        { rootMargin: '200px' },
    );
    observer.observe(canvas.value);
});

onBeforeUnmount(() => observer?.disconnect());
</script>

<template>
    <div class="grid gap-4 md:grid-cols-3">
        <address class="not-italic">
            <span v-if="place.name" class="block font-medium">{{ place.name }}</span>
            <span v-if="place.address" class="block whitespace-pre-line">{{ place.address }}</span>
        </address>
        <template v-if="canDraw(tiles)">
            <div
                v-if="tiles.askFirst && !asked"
                class="grid min-h-64 place-content-center gap-2 rounded-lg border border-dashed p-4 text-center text-sm md:col-span-2"
            >
                <p>{{ t('The map loads from :host, which may set cookies.', { host: host(tiles) }) }}</p>
                <button type="button" class="underline underline-offset-4" @click="ask">{{ t('Show the map') }}</button>
            </div>
            <div
                v-else
                ref="canvas"
                class="min-h-64 overflow-hidden rounded-lg md:col-span-2"
                role="region"
                :aria-label="t('Map')"
            />
        </template>
    </div>
</template>
