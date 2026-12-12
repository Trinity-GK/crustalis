<script setup lang="ts">
// A translated sentence with elements in it, such as a <LocalTime> in “Last used :date”: each
// `:name` in `text` is filled by the slot of that name. Translate with t() as usual and pass the
// result, so the translation check still finds the key.
import { computed } from 'vue';

const props = defineProps<{ text: string }>();

const parts = computed(() => props.text.split(/(:[a-z][a-z0-9_]*)/i));
</script>

<template>
    <template v-for="(part, index) in parts" :key="index">
        <slot v-if="part.startsWith(':') && $slots[part.slice(1)]" :name="part.slice(1)" />
        <template v-else>{{ part }}</template>
    </template>
</template>
