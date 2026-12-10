<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { VDivider } from 'vuetify/components/VDivider';

const props = withDefaults(
    defineProps<{ orientation?: 'horizontal' | 'vertical'; decorative?: boolean; class?: HTMLAttributes['class'] }>(),
    { orientation: 'horizontal', decorative: true },
);
</script>

<template>
    <VDivider data-slot="separator" :vertical="orientation === 'vertical'" :class="props.class" />
</template>
