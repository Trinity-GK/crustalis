<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import Divider from 'primevue/divider';

const props = withDefaults(
    defineProps<{ orientation?: 'horizontal' | 'vertical'; decorative?: boolean; class?: HTMLAttributes['class'] }>(),
    { orientation: 'horizontal', decorative: true },
);
</script>

<template>
    <Divider data-slot="separator" :layout="orientation" :class="['m-0!', props.class]" />
</template>
