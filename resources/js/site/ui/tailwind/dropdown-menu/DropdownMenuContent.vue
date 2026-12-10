<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { inject, nextTick, ref, watch } from 'vue';
import { menuContext } from '.';

const props = withDefaults(defineProps<{ align?: 'start' | 'center' | 'end'; class?: HTMLAttributes['class'] }>(), {
    align: 'center',
});
const menu = inject(menuContext)!;
const content = ref<HTMLElement>();

const items = () => [...(content.value?.querySelectorAll<HTMLElement>('[role="menuitem"]') ?? [])];

watch(menu.open, async (open) => {
    if (!open) return;
    await nextTick();
    items()[0]?.focus();
});

function move(step: number) {
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    all[(at + step + all.length) % all.length]?.focus();
}
</script>

<template>
    <div
        v-if="menu.open.value"
        :id="menu.id"
        ref="content"
        role="menu"
        data-slot="dropdown-menu-content"
        :class="
            cn(
                'bg-popover text-popover-foreground absolute top-full z-50 mt-1 min-w-[8rem] overflow-y-auto rounded-md border p-1 shadow-md',
                align === 'end' ? 'right-0' : align === 'start' ? 'left-0' : 'left-1/2 -translate-x-1/2',
                props.class,
            )
        "
        @keydown.down.prevent="move(1)"
        @keydown.up.prevent="move(-1)"
        @keydown.tab="menu.close()"
    >
        <slot />
    </div>
</template>
