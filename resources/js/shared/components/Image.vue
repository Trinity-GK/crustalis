<script setup lang="ts">
// A media-library image for either bundle, like @nuxt/image's <NuxtPicture>: AVIF for browsers that
// take it, the original format otherwise, each at the widths `/img` makes on demand. `sizes` tells
// the browser how wide it's shown so it fetches no more than it needs; `width`/`height` keep the
// page from jumping while it loads.
import { computed } from 'vue';
import { extensionOf, hasAvif, srcset, type ImageSource } from '@/shared/images';

// Attributes such as class belong on the <img>, not the <picture> around it.
defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<{
        media: ImageSource & { height: number; alt?: string | null };
        sizes?: string;
        alt?: string;
        /** The widest copy to offer, in pixels. */
        max?: number;
        loading?: 'lazy' | 'eager';
    }>(),
    { sizes: '100vw', alt: undefined, max: 1920, loading: 'lazy' },
);

const fallback = computed(() => srcset(props.media, extensionOf(props.media), props.max));
const avif = computed(() => (hasAvif(props.media) ? srcset(props.media, 'avif', props.max) : ''));
const src = computed(() => fallback.value.split(', ').at(-1)?.split(' ')[0]);
</script>

<template>
    <picture>
        <source v-if="avif" type="image/avif" :srcset="avif" :sizes="sizes" />
        <img
            :src="src"
            :srcset="fallback"
            :sizes="sizes"
            :width="media.width"
            :height="media.height"
            :alt="alt ?? media.alt ?? ''"
            :loading="loading"
            decoding="async"
            v-bind="$attrs"
        />
    </picture>
</template>
