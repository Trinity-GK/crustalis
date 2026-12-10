<script setup lang="ts">
import { defineAsyncComponent, type Component } from 'vue';
import { footerItems as loaders } from 'virtual:cms-modules/site';

// Items installed modules add to the site's footer, such as the consent module's privacy choices:
// each module's `resources/js/site/FooterItem.vue`. Each decides for itself whether to show (from its
// shared props).
const components: Component[] = Object.values(loaders).map((load) => defineAsyncComponent(load));
</script>

<template>
    <component :is="component" v-for="(component, index) in components" :key="index" />
</template>
