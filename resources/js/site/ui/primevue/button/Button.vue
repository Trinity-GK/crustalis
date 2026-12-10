<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import PButton from 'primevue/button';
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
    default: {},
    destructive: { severity: 'danger' },
    outline: { severity: 'secondary', variant: 'outlined' },
    secondary: { severity: 'secondary' },
    ghost: { severity: 'secondary', variant: 'text' },
    link: { variant: 'link' },
} as const;

const look = computed(() => ({
    ...looks[props.variant],
    size:
        props.size.endsWith('xs') || props.size.endsWith('sm')
            ? 'small'
            : props.size.endsWith('lg')
              ? 'large'
              : undefined,
}));
const iconOnly = computed(() => props.size.startsWith('icon'));
</script>

<template>
    <!-- `as-child`: PrimeVue hands over its button classes, which go on the child (a link, usually). -->
    <PButton v-if="asChild" v-slot="slotProps" as-child v-bind="look">
        <Primitive
            as-child
            data-slot="button"
            v-bind="slotProps.a11yAttrs"
            :class="[slotProps.class, { 'p-button-icon-only': iconOnly }, props.class]"
        >
            <slot />
        </Primitive>
    </PButton>
    <PButton
        v-else
        data-slot="button"
        :as="as"
        :type="type"
        :disabled="disabled"
        v-bind="look"
        :class="[{ 'p-button-icon-only': iconOnly }, props.class]"
    >
        <slot />
    </PButton>
</template>
