<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import UCard from '@nuxt/ui/components/Card.vue';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
</script>

<template>
    <UCard data-slot="card" :class="props.class" :ui="{ body: 'flex flex-col gap-6 px-0 py-6 sm:px-0 sm:py-6' }">
        <slot />
    </UCard>
</template>
