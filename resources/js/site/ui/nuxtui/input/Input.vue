<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import UInput from '@nuxt/ui/components/Input.vue';

defineOptions({ inheritAttrs: false });
const props = defineProps<{ class?: HTMLAttributes['class'] }>();
const model = defineModel<string | number>();
</script>

<template>
    <UInput v-model="model" data-slot="input" v-bind="$attrs" :class="['w-full', props.class]" />
</template>
