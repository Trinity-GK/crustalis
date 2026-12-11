<script setup lang="ts">
import PageMeta from '@/admin/components/PageMeta.vue';
import type { PluginScreen as Screen } from '@/shared/types';
import PluginScreen from '../../../components/PluginScreen.vue';

// One of a plugin's admin screens (modules/plugins/src/admin/plugin_screens.rs).
defineProps<{ plugin: { key: string; name: string }; base: string; path: string; screen: Screen }>();
</script>

<template>
    <PageMeta :title="screen.title" />
    <p v-if="screen.description" class="mb-6 max-w-prose text-sm text-muted">{{ screen.description }}</p>
    <PluginScreen :screen="screen" :base="base" />
    <p class="mt-8 text-xs text-muted">{{ plugin.name }}</p>
</template>
