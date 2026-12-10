<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { VChip } from 'vuetify/components/VChip';

const props = withDefaults(
    defineProps<{ variant?: 'default' | 'secondary' | 'destructive' | 'outline'; class?: HTMLAttributes['class'] }>(),
    { variant: 'default' },
);
const looks = {
    default: { variant: 'flat', class: 'bg-primary text-primary-foreground' },
    secondary: { variant: 'tonal', class: 'text-foreground' },
    destructive: { variant: 'flat', class: 'bg-destructive text-white' },
    outline: { variant: 'outlined', class: 'text-foreground' },
} as const;
</script>

<template>
    <VChip
        data-slot="badge"
        size="small"
        :variant="looks[variant].variant"
        :class="[looks[variant].class, props.class]"
    >
        <slot />
    </VChip>
</template>
