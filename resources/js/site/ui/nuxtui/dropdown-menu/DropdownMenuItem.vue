<script setup lang="ts">
import type { DropdownMenuItemProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { DropdownMenuItem, useForwardProps } from 'reka-ui';
import { styles } from '../styles';

const props = withDefaults(
    defineProps<DropdownMenuItemProps & { class?: HTMLAttributes['class']; variant?: 'default' | 'destructive' }>(),
    { variant: 'default' },
);
const forwardedProps = useForwardProps(reactiveOmit(props, 'variant', 'class'));
</script>

<template>
    <DropdownMenuItem
        data-slot="dropdown-menu-item"
        :data-variant="variant"
        v-bind="forwardedProps"
        :class="cn(styles.menuItem, props.class)"
    >
        <slot />
    </DropdownMenuItem>
</template>
