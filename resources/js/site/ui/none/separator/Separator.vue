<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';

const props = withDefaults(
    defineProps<{ orientation?: 'horizontal' | 'vertical'; decorative?: boolean; class?: HTMLAttributes['class'] }>(),
    { orientation: 'horizontal', decorative: true },
);
</script>

<template>
    <hr v-if="orientation === 'horizontal'" data-slot="separator" :class="props.class" />
    <span
        v-else
        data-slot="separator"
        :role="decorative ? 'none' : 'separator'"
        aria-orientation="vertical"
        :class="cn('border-l', props.class)"
    />
</template>
