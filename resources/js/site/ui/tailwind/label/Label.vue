<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';

const props = defineProps<{ for?: string; class?: HTMLAttributes['class'] }>();
</script>

<template>
    <label
        data-slot="label"
        :for="props.for"
        :class="
            cn(
                'flex items-center gap-2 text-sm leading-none font-medium select-none peer-disabled:cursor-not-allowed peer-disabled:opacity-50',
                props.class,
            )
        "
    >
        <slot />
    </label>
</template>
