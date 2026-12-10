<script setup lang="ts">
import type { SeparatorProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { Separator } from 'reka-ui';

const props = withDefaults(defineProps<SeparatorProps & { class?: HTMLAttributes['class'] }>(), {
    orientation: 'horizontal',
    decorative: true,
});
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <Separator data-slot="separator" v-bind="delegatedProps" :class="['ui-separator', props.class]" />
</template>
