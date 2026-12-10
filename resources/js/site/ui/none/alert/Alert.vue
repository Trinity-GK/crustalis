<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import type { AlertVariants } from '.';
import { cn } from 'cn';

const props = defineProps<{
    class?: HTMLAttributes['class'];
    variant?: AlertVariants['variant'];
}>();
</script>

<template>
    <div data-slot="alert" :class="cn(props.class)" role="alert">
        <slot />
    </div>
</template>
