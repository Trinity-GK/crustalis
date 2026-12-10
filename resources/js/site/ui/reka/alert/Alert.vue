<script setup lang="ts">
import type { HTMLAttributes } from 'vue';

const props = withDefaults(defineProps<{ variant?: 'default' | 'destructive'; class?: HTMLAttributes['class'] }>(), {
    variant: 'default',
});
</script>

<template>
    <div data-slot="alert" :data-variant="variant" role="alert" :class="['ui-alert', props.class]">
        <slot />
    </div>
</template>
