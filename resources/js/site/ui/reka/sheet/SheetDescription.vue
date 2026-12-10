<script setup lang="ts">
import type { DialogDescriptionProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { DialogDescription } from 'reka-ui';
import { styles } from '../styles';

const props = defineProps<DialogDescriptionProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <DialogDescription
        data-slot="sheet-description"
        v-bind="delegatedProps"
        :class="cn(styles.sheetDescription, props.class)"
    >
        <slot />
    </DialogDescription>
</template>
