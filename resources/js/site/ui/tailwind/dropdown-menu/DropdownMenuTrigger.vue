<script setup lang="ts">
import { inject } from 'vue';
import { Slot } from '../slot';
import { menuContext } from '.';

defineProps<{ asChild?: boolean }>();
const menu = inject(menuContext)!;
</script>

<template>
    <component
        :is="asChild ? Slot : 'button'"
        v-bind="asChild ? {} : { type: 'button' }"
        data-slot="dropdown-menu-trigger"
        aria-haspopup="menu"
        :aria-expanded="menu.open.value"
        :aria-controls="menu.open.value ? menu.id : undefined"
        @click="menu.open.value = !menu.open.value"
    >
        <slot />
    </component>
</template>
