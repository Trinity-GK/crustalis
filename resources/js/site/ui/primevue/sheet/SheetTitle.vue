<script setup lang="ts">
import type { DialogTitleProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { DialogTitle } from 'reka-ui';
import { styles } from '../styles';

const props = defineProps<DialogTitleProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <DialogTitle data-slot="sheet-title" v-bind="delegatedProps" :class="cn(styles.sheetTitle, props.class)">
        <slot />
    </DialogTitle>
</template>
