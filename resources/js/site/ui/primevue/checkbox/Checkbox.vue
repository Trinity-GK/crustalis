<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import PCheckbox from 'primevue/checkbox';

const props = defineProps<{ id?: string; disabled?: boolean; class?: HTMLAttributes['class'] }>();
const checked = defineModel<boolean>({ default: false });
</script>

<template>
    <PCheckbox v-model="checked" binary data-slot="checkbox" :input-id="id" :disabled="disabled" :class="props.class" />
</template>
