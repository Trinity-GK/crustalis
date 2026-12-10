<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import InputText from 'primevue/inputtext';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
const model = defineModel<string | number>();
</script>

<template>
    <InputText
        :model-value="model === undefined ? undefined : String(model)"
        data-slot="input"
        fluid
        :class="props.class"
        @update:model-value="model = $event ?? ''"
    />
</template>
