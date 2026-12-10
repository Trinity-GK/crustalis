<script setup lang="ts">
import type { LabelProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { Label } from 'reka-ui';
import { styles } from '../styles';

const props = defineProps<LabelProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <Label data-slot="label" v-bind="delegatedProps" :class="cn(styles.label, props.class)">
        <slot />
    </Label>
</template>
