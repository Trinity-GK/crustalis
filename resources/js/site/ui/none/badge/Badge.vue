<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import type { BadgeVariants } from '.';
import { cn } from 'cn';
import { Slot } from '../slot';

const props = withDefaults(
    defineProps<{
        variant?: BadgeVariants['variant'];
        as?: string;
        asChild?: boolean;
        class?: HTMLAttributes['class'];
    }>(),
    { as: 'span' },
);
</script>

<template>
    <component :is="asChild ? Slot : as" data-slot="badge" :class="cn(props.class)">
        <slot />
    </component>
</template>
