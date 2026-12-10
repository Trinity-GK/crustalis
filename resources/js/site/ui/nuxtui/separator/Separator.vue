<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import USeparator from '@nuxt/ui/components/Separator.vue';

const props = withDefaults(
    defineProps<{ orientation?: 'horizontal' | 'vertical'; decorative?: boolean; class?: HTMLAttributes['class'] }>(),
    { orientation: 'horizontal', decorative: true },
);
</script>

<template>
    <USeparator data-slot="separator" :orientation="orientation" :decorative="decorative" :class="props.class" />
</template>
