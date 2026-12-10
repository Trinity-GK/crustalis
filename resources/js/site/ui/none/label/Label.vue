<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';

const props = defineProps<{ for?: string; class?: HTMLAttributes['class'] }>();
</script>

<template>
    <label data-slot="label" :for="props.for" :class="cn(props.class)">
        <slot />
    </label>
</template>
