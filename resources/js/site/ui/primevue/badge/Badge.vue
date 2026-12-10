<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import Tag from 'primevue/tag';

const props = withDefaults(
    defineProps<{ variant?: 'default' | 'secondary' | 'destructive' | 'outline'; class?: HTMLAttributes['class'] }>(),
    { variant: 'default' },
);
const severity = { default: undefined, secondary: 'secondary', destructive: 'danger', outline: 'contrast' } as const;
</script>

<template>
    <Tag
        data-slot="badge"
        :severity="severity[variant]"
        :class="[
            variant === 'outline' ? 'border border-current bg-transparent! text-(--p-text-color)!' : '',
            props.class,
        ]"
    >
        <slot />
    </Tag>
</template>
