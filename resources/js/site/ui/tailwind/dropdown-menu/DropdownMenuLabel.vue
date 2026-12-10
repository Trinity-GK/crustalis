<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
</script>

<template>
    <div data-slot="dropdown-menu-label" :class="cn('px-2 py-1.5 text-sm font-medium', props.class)">
        <slot />
    </div>
</template>
