<script setup lang="ts">
// A small map of one place, drawn once it's in view, or behind a "Show the map" button when the
// tiles' host may set cookies. Nothing when the site can't draw maps.
import { usePage } from '@inertiajs/vue3';
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from '@/shared/i18n';
import { type Marker, type Tiles, canDraw, draw, host } from '../map';

const props = defineProps<{ marker: Marker }>();

const page = usePage();
const { t, locale } = useI18n();
const tiles = computed(() => page.props.modules.maps as Tiles | undefined);
const canvas = ref<HTMLElement>();
const asked = ref(false);
let observer: IntersectionObserver | undefined;

function show(): void {
    if (canvas.value && canDraw(tiles.value))
        void draw(canvas.value, tiles.value, [props.marker], { lang: locale.value });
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
    <template v-if="canDraw(tiles)">
        <div
            v-if="tiles.askFirst && !asked"
            class="grid min-h-64 place-content-center gap-2 rounded-lg border border-dashed p-4 text-center text-sm"
        >
            <p>{{ t('The map loads from :host, which may set cookies.', { host: host(tiles) }) }}</p>
            <button type="button" class="underline underline-offset-4" @click="ask">{{ t('Show the map') }}</button>
        </div>
        <div v-else ref="canvas" class="min-h-64 overflow-hidden rounded-lg" role="region" :aria-label="t('Map')" />
    </template>
</template>
