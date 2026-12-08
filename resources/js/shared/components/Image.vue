<script setup lang="ts">
// A media-library image for either bundle, like @nuxt/image's <NuxtPicture>: AVIF for browsers that
// take it, the original format otherwise, each at the widths the image provider makes. The server
// builds the URLs (`Media::sources`), since a provider's may be signed. `sizes` tells the browser how
// wide it's shown so it fetches no more than it needs; width/height keep the page from jumping.
import type { ImageSources } from '@/shared/types';

// Attributes such as class belong on the <img>, not the <picture> around it.
defineOptions({ inheritAttrs: false });

withDefaults(
    defineProps<{
        sources: ImageSources;
        alt: string;
        sizes?: string;
        loading?: 'lazy' | 'eager';
    }>(),
    { sizes: '100vw', loading: 'lazy' },
);
</script>

<template>
    <picture>
        <source v-if="sources.avif" type="image/avif" :srcset="sources.avif" :sizes="sizes" />
        <img
            :src="sources.src"
            :srcset="sources.srcset"
            :sizes="sizes"
            :width="sources.width"
            :height="sources.height"
            :alt="alt"
            :loading="loading"
            decoding="async"
            v-bind="$attrs"
        />
    </picture>
</template>
