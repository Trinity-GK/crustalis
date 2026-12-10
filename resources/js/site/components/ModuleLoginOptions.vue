<script setup lang="ts">
import { defineAsyncComponent, type Component } from 'vue';
import { loginOptions as loaders } from 'virtual:cms-modules/site';

// Other ways to sign in that installed modules offer under the login (and sign-up) form, such as an email link or
// a passkey: each module's `resources/js/site/LoginOption.vue`. Each decides for itself whether to show
// (from its shared props) and whether it belongs on the page it's on: \`on\` is passed down.
defineProps<{ on: 'login' | 'register' }>();

const components: Component[] = Object.values(loaders).map((load) => defineAsyncComponent(load));
</script>

<template>
    <component :is="component" v-for="(component, index) in components" :key="index" :on="on" />
</template>
