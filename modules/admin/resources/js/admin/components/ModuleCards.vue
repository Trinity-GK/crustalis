<script setup lang="ts">
import { defineAsyncComponent, type Component } from 'vue';
import { cards as loaders } from 'virtual:cms-modules/admin';

// Cards installed modules add to the overview: each module's `resources/js/admin/DashboardCard.vue`,
// given the data its `DashboardHooks::dashboard` sent.
defineProps<{ cards: Record<string, unknown> }>();

const components: Record<string, Component> = Object.fromEntries(
    Object.entries(loaders).map(([name, load]) => [name, defineAsyncComponent(load)]),
);
</script>

<template>
    <template v-for="(data, name) in cards" :key="name">
        <component :is="components[name]" v-if="components[name]" :data="data" class="mt-6" />
    </template>
</template>
