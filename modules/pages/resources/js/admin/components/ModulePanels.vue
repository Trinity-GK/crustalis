<script setup lang="ts">
import { defineAsyncComponent, type Component } from 'vue';
import { panels as loaders } from 'virtual:cms-modules/admin';

// Panels installed modules add to the page and entry editors: each module's
// `resources/js/admin/EditorPanel.vue`, given the data its `PageHooks::editor_panel` sent.
defineProps<{ pageId: number; panels: Record<string, unknown> }>();

const components: Record<string, Component> = Object.fromEntries(
    Object.entries(loaders).map(([name, load]) => [name, defineAsyncComponent(load)]),
);
</script>

<template>
    <template v-for="(data, name) in panels" :key="name">
        <component :is="components[name]" v-if="components[name]" :page-id="pageId" :data="data" />
    </template>
</template>
