<script setup lang="ts">
// A media-library image for either bundle, like @nuxt/image's <NuxtPicture>: the formats the server's
// IMAGE_FORMATS offers (AVIF first), then the original format, each at the widths the image provider makes. The
// server builds the URLs (`Media::sources`), since a provider's may be signed. `sizes` tells the
// browser how wide it's shown so it fetches no more than it needs; width/height keep the page from
// jumping. A `preset` (image-presets.json, shared with the server) supplies `sizes` and its shape.
import type { ImageSources } from '@/shared/types';
import presets from '@/shared/image-presets.json';
import { computed, onMounted, ref, watch } from 'vue';

export type ImagePreset = keyof typeof presets;

// Attributes such as class belong on the <img>, not the <picture> around it.
defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        sources: ImageSources;
        alt: string;
        preset?: ImagePreset;
        sizes?: string;
        loading?: 'lazy' | 'eager';
    }>(),
    { loading: 'lazy', preset: undefined, sizes: undefined },
);

const shape = computed(() => (props.preset ? presets[props.preset] : undefined));
const sizes = computed(() => props.sizes ?? shape.value?.sizes ?? '100vw');

// The focal point, for wherever CSS crops the image (object-cover). Set through the CSSOM rather than
// a style attribute: the public site's CSP allows no inline styles, and that rule doesn't cover this.
const img = ref<HTMLImageElement>();
function position(): void {
    if (img.value) img.value.style.objectPosition = props.sources.position;
}

// The blurred placeholder is a data: image behind the real one (in the server-rendered HTML too, and
// allowed by img-src), removed once the image has loaded so transparent images don't show it.
const loaded = ref(false);
onMounted(() => {
    position();
    if (img.value?.complete && img.value.naturalWidth > 0) loaded.value = true;
});
watch(() => props.sources.position, position);
watch(
    () => props.sources.src,
    () => (loaded.value = false),
);
</script>

<template>
    <span class="relative block overflow-hidden">
        <img
            v-if="sources.placeholder && !loaded"
            :src="sources.placeholder"
            alt=""
            aria-hidden="true"
            class="pointer-events-none absolute inset-0 size-full scale-110 object-cover blur-lg"
            data-placeholder
        />
        <picture>
            <source v-if="sources.avif" type="image/avif" :srcset="sources.avif" :sizes="sizes" />
            <source v-if="sources.webp" type="image/webp" :srcset="sources.webp" :sizes="sizes" />
            <img
                ref="img"
                :src="sources.src"
                :srcset="sources.srcset"
                :sizes="sizes"
                :width="sources.width"
                :height="sources.height"
                :alt="alt"
                :loading="loading"
                decoding="async"
                class="relative"
                :class="shape?.class"
                v-bind="$attrs"
                @load="loaded = true"
            />
        </picture>
    </span>
</template>
