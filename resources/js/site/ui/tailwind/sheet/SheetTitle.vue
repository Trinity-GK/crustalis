<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { inject } from 'vue';
import { sheetContext } from '.';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
const sheet = inject(sheetContext)!;
</script>

<template>
    <h2 :id="sheet.titleId" data-slot="sheet-title" :class="cn('text-foreground font-semibold', props.class)">
        <slot />
    </h2>
</template>
