<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import PCard from 'primevue/card';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
</script>

<template>
    <PCard data-slot="card" :class="props.class">
        <template #content>
            <div class="flex flex-col gap-4">
                <slot />
            </div>
        </template>
    </PCard>
</template>
