<script setup lang="ts">
// Renders its content only in the browser, like Nuxt's <ClientOnly>. On the server, and during
// hydration (when the browser's first render must match the server's HTML), the `fallback` slot shows
// instead. Use it for anything that depends on the browser: the visitor's time zone, window size,
// local storage.
import { onMounted, ref } from 'vue';

const mounted = ref(false);
onMounted(() => (mounted.value = true));
</script>

<template>
    <slot v-if="mounted" />
    <slot v-else name="fallback" />
</template>
