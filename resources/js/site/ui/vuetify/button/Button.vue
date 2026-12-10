<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { Primitive } from 'reka-ui';
import { computed } from 'vue';
import { VBtn } from 'vuetify/components/VBtn';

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

// Vuetify's variants, coloured with the site's palette rather than its (switched off) theme.
const looks = {
    default: { variant: 'flat', class: 'bg-primary text-primary-foreground' },
    destructive: { variant: 'flat', class: 'bg-destructive text-white' },
    outline: { variant: 'outlined', class: 'border-border text-foreground' },
    secondary: { variant: 'tonal', class: 'text-foreground' },
    ghost: { variant: 'text', class: 'text-foreground' },
    link: { variant: 'plain', class: 'text-primary underline-offset-4 hover:underline' },
} as const;
const sizes = { default: 'default', xs: 'x-small', sm: 'small', lg: 'large' } as const;

const look = computed(() => looks[props.variant]);
const size = computed(() => sizes[props.size.replace('icon-', '').replace('icon', 'default') as keyof typeof sizes]);
const icon = computed(() => props.size.startsWith('icon'));
// `as-child`: the child (a link, usually) gets Vuetify's button classes.
const childClass = computed(() => [
    'v-btn v-btn--density-default normal-case',
    `v-btn--size-${size.value} v-btn--variant-${look.value.variant}`,
    { 'v-btn--icon': icon.value },
    look.value.class,
    props.class,
]);
</script>

<template>
    <Primitive v-if="asChild" as-child data-slot="button" :class="childClass">
        <slot />
    </Primitive>
    <VBtn
        v-else
        data-slot="button"
        :tag="as"
        :type="type"
        :disabled="disabled"
        :variant="look.variant"
        :size="size"
        :icon="icon"
        :class="['normal-case', look.class, props.class]"
    >
        <slot />
    </VBtn>
</template>
