<script setup lang="ts">
// Sections plugins show under a page, from the plugins module's `page_section`
// (modules/plugins/src/lib.rs). `html` is cleaned on the server with the page body's allowlist.
defineProps<{ data: { sections: { key: string; html: string }[] } }>();
</script>

<template>
    <section
        v-for="section in data.sections"
        :key="section.key"
        class="cms-plugin-section prose mt-10 max-w-none dark:prose-invert"
        :data-plugin="section.key"
    >
        <!-- eslint-disable-next-line vue/no-v-html -- sanitised on the server -->
        <div v-html="section.html" />
    </section>
</template>
