<script setup lang="ts">
import { provide, useId } from 'vue';
import { sheetContext } from '.';

const open = defineModel<boolean>('open', { default: false });
provide(sheetContext, { open, titleId: useId() });
</script>

<template>
    <slot />
</template>
