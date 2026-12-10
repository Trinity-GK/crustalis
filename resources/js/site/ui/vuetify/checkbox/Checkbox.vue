<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { VCheckboxBtn } from 'vuetify/components/VCheckbox';

const props = defineProps<{ id?: string; disabled?: boolean; class?: HTMLAttributes['class'] }>();
const checked = defineModel<boolean>({ default: false });
</script>

<template>
    <VCheckboxBtn
        v-model="checked"
        data-slot="checkbox"
        :id="id"
        :disabled="disabled"
        density="compact"
        :class="['text-primary flex-none', props.class]"
    />
</template>
