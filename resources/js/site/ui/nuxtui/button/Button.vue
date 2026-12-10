<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import UButton from '@nuxt/ui/components/Button.vue';
import theme from '#build/ui/button';
import { tv } from '@nuxt/ui/utils/tv';
import { Primitive } from 'reka-ui';
import { computed } from 'vue';

const props = withDefaults(
    defineProps<{
        variant?: 'default' | 'destructive' | 'outline' | 'secondary' | 'ghost' | 'link';
        size?: 'default' | 'xs' | 'sm' | 'lg' | 'icon' | 'icon-xs' | 'icon-sm' | 'icon-lg';
        as?: string;
        asChild?: boolean;
        type?: 'button' | 'submit' | 'reset';
        disabled?: boolean;
        class?: HTMLAttributes['class'];
    }>(),
    { variant: 'default', size: 'default', as: 'button', type: 'button' },
);

const looks = {
    default: { color: 'primary', variant: 'solid' },
    destructive: { color: 'error', variant: 'solid' },
    outline: { color: 'neutral', variant: 'outline' },
    secondary: { color: 'neutral', variant: 'soft' },
    ghost: { color: 'neutral', variant: 'ghost' },
    link: { color: 'primary', variant: 'link' },
} as const;
const sizes = {
    default: { size: 'md', square: false },
    xs: { size: 'xs', square: false },
    sm: { size: 'sm', square: false },
    lg: { size: 'lg', square: false },
    icon: { size: 'md', square: true },
    'icon-xs': { size: 'xs', square: true },
    'icon-sm': { size: 'sm', square: true },
    'icon-lg': { size: 'lg', square: true },
} as const;

const look = computed(() => ({ ...looks[props.variant], ...sizes[props.size] }));
// `as-child` hands Nuxt UI's button classes to the child (a link, usually) instead of a <button>.
const childClass = computed(() => tv(theme)(look.value).base({ class: ['justify-center', props.class] }));
</script>

<template>
    <Primitive v-if="asChild" as-child data-slot="button" :class="childClass">
        <slot />
    </Primitive>
    <UButton
        v-else
        data-slot="button"
        :as="as"
        :type="type"
        :disabled="disabled"
        :color="look.color"
        :variant="look.variant"
        :size="look.size"
        :square="look.square"
        :class="['justify-center', props.class]"
    >
        <slot />
    </UButton>
</template>
