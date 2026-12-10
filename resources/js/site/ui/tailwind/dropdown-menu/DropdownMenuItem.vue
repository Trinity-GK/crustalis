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
        :class="
            cn(
                `hover:bg-accent hover:text-accent-foreground focus:bg-accent focus:text-accent-foreground data-[variant=destructive]:text-destructive relative flex w-full cursor-default items-center gap-2 rounded-sm px-2 py-1.5 text-left text-sm outline-hidden select-none [&_svg]:pointer-events-none [&_svg]:shrink-0 [&_svg:not([class*='size-'])]:size-4 [&_svg:not([class*='text-'])]:text-muted-foreground`,
                props.class,
            )
        "
        @click="choose"
    >
        <slot />
    </component>
</template>
