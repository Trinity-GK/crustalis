<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import UCheckbox from '@nuxt/ui/components/Checkbox.vue';

const props = defineProps<{ id?: string; disabled?: boolean; class?: HTMLAttributes['class'] }>();
const checked = defineModel<boolean | 'indeterminate'>({ default: false });
</script>

<template>
    <UCheckbox v-model="checked" data-slot="checkbox" :id="id" :disabled="disabled" :class="props.class" />
</template>
