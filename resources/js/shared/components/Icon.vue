<script setup lang="ts">
// One icon component for both bundles, like @nuxt/icon: `<Icon name="lucide:house" />`. Only the
// icons the code names are bundled (resources/js/vite/icons.ts), rendered as inline SVG so the
// server-rendered HTML has them. Sized 1em by default and coloured with currentColor; a class like
// `size-4` overrides the size.
import icons from 'virtual:cms-icons';
import { computed } from 'vue';

const props = defineProps<{ name: string; size?: string | number; label?: string }>();

const icon = computed(() => icons[props.name]);

if (import.meta.env.DEV && !icons[props.name]) {
    console.warn(`<Icon>: "${props.name}" isn't bundled. Write the name out in the code, or add it to the safelist.`);
}
</script>

<template>
    <svg
        v-if="icon"
        xmlns="http://www.w3.org/2000/svg"
        :viewBox="icon.viewBox"
        :width="size ?? '1em'"
        :height="size ?? '1em'"
        :role="label ? 'img' : undefined"
        :aria-label="label"
        :aria-hidden="label ? undefined : 'true'"
        focusable="false"
        v-html="icon.body"
    />
</template>
