<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import UBadge from '@nuxt/ui/components/Badge.vue';

const props = withDefaults(
    defineProps<{ variant?: 'default' | 'secondary' | 'destructive' | 'outline'; class?: HTMLAttributes['class'] }>(),
    { variant: 'default' },
);
const looks = {
    default: { color: 'primary', variant: 'solid' },
    secondary: { color: 'neutral', variant: 'soft' },
    destructive: { color: 'error', variant: 'solid' },
    outline: { color: 'neutral', variant: 'outline' },
} as const;
</script>

<template>
    <UBadge data-slot="badge" :color="looks[variant].color" :variant="looks[variant].variant" :class="props.class">
        <slot />
    </UBadge>
</template>
