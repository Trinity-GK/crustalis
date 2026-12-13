<script setup lang="ts">
import { defineAsyncComponent, type Component } from 'vue';
import { sections as loaders } from 'virtual:cms-modules/site';

// Sections installed modules show under a page (comments, for example): each module's
// `resources/js/site/PageSection.vue`, given the data its `PageHooks::page_section` sent.
defineProps<{ sections: Record<string, unknown> }>();

const components: Record<string, Component> = Object.fromEntries(
    Object.entries(loaders).map(([name, load]) => [name, defineAsyncComponent(load)]),
);
</script>

<template>
    <template v-for="(data, name) in sections" :key="name">
        <component :is="components[name]" v-if="components[name]" :data="data" />
    </template>
</template>
