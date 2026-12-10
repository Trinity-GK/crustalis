<script setup lang="ts">
import { defineAsyncComponent, type Component } from 'vue';
import { headerItems as loaders } from 'virtual:cms-modules/admin';

// Items installed modules add to the admin's top bar, such as the notifications bell: each module's
// `resources/js/admin/HeaderItem.vue`. Each decides for itself whether to show (from its shared props).
const components: Component[] = Object.values(loaders).map((load) => defineAsyncComponent(load));
</script>

<template>
    <component :is="component" v-for="(component, index) in components" :key="index" />
</template>
