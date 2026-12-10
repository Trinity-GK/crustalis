<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { inject } from 'vue';
import { Slot } from '../slot';
import { menuContext } from '.';

const props = withDefaults(
    defineProps<{ asChild?: boolean; variant?: 'default' | 'destructive'; class?: HTMLAttributes['class'] }>(),
    { variant: 'default' },
);
const emit = defineEmits<{ select: [event: Event] }>();
const menu = inject(menuContext)!;

function choose(event: Event) {
    emit('select', event);
    menu.close(true);
}
</script>

<template>
    <component
        :is="asChild ? Slot : 'button'"
        v-bind="asChild ? {} : { type: 'button' }"
        role="menuitem"
        tabindex="-1"
        data-slot="dropdown-menu-item"
        :data-variant="variant"
        :class="cn('flex w-full items-center gap-2 text-left', props.class)"
        @click="choose"
    >
        <slot />
    </component>
</template>
