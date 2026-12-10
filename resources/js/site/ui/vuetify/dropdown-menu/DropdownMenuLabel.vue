<script setup lang="ts">
import type { DropdownMenuLabelProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { DropdownMenuLabel } from 'reka-ui';
import { styles } from '../styles';

const props = defineProps<DropdownMenuLabelProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <DropdownMenuLabel
        data-slot="dropdown-menu-label"
        v-bind="delegatedProps"
        :class="cn(styles.menuLabel, props.class)"
    >
        <slot />
    </DropdownMenuLabel>
</template>
