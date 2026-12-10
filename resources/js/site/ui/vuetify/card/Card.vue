<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { VCard } from 'vuetify/components/VCard';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
</script>

<template>
    <VCard data-slot="card" :class="['flex flex-col gap-4 py-4', props.class]">
        <slot />
    </VCard>
</template>
