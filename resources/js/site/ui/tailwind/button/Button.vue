<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import type { ButtonVariants } from '.';
import { cn } from 'cn';
import { Slot } from '../slot';
import { buttonVariants } from '.';

const props = withDefaults(
    defineProps<{
        variant?: ButtonVariants['variant'];
        size?: ButtonVariants['size'];
        as?: string;
        asChild?: boolean;
        type?: 'button' | 'submit' | 'reset';
        class?: HTMLAttributes['class'];
    }>(),
    { as: 'button' },
);
</script>

<template>
    <component
        :is="asChild ? Slot : as"
        :type="asChild || as !== 'button' ? undefined : (type ?? 'button')"
        data-slot="button"
        :data-variant="variant"
        :data-size="size"
        :class="cn(buttonVariants({ variant, size }), props.class)"
    >
        <slot />
    </component>
</template>
