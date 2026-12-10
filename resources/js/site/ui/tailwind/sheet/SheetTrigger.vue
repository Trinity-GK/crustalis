<script setup lang="ts">
import { inject } from 'vue';
import { Slot } from '../slot';
import { sheetContext } from '.';

defineProps<{ asChild?: boolean }>();
const sheet = inject(sheetContext)!;
</script>

<template>
    <component
        :is="asChild ? Slot : 'button'"
        v-bind="asChild ? {} : { type: 'button' }"
        data-slot="sheet-trigger"
        aria-haspopup="dialog"
        :aria-expanded="sheet.open.value"
        @click="sheet.open.value = true"
    >
        <slot />
    </component>
</template>
