<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { VTextField } from 'vuetify/components/VTextField';

defineOptions({ inheritAttrs: false });
const props = defineProps<{ class?: HTMLAttributes['class'] }>();
const model = defineModel<string | number>();
</script>

<template>
    <VTextField
        v-model="model"
        data-slot="input"
        v-bind="$attrs"
        variant="outlined"
        density="compact"
        hide-details
        :class="['w-full', props.class]"
    />
</template>
