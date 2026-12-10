<script setup lang="ts">
import type { DropdownMenuSeparatorProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { DropdownMenuSeparator } from 'reka-ui';
import { styles } from '../styles';

const props = defineProps<DropdownMenuSeparatorProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <DropdownMenuSeparator
        data-slot="dropdown-menu-separator"
        v-bind="delegatedProps"
        :class="cn(styles.menuSeparator, props.class)"
    />
</template>
