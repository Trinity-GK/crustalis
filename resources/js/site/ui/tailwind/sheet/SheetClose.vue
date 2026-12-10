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
        data-slot="sheet-close"
        @click="sheet.open.value = false"
    >
        <slot />
    </component>
</template>
