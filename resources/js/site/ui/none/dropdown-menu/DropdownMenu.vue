<script setup lang="ts">
import { onBeforeUnmount, onMounted, provide, ref, useId } from 'vue';
import { menuContext } from '.';

const open = defineModel<boolean>('open', { default: false });
const root = ref<HTMLElement>();

function close(refocus = false) {
    open.value = false;
    if (refocus) root.value?.querySelector<HTMLElement>('[aria-haspopup="menu"]')?.focus();
}

function outside(event: PointerEvent) {
    if (open.value && !root.value?.contains(event.target as Node)) close();
}

provide(menuContext, { open, id: useId(), close });
onMounted(() => document.addEventListener('pointerdown', outside));
onBeforeUnmount(() => document.removeEventListener('pointerdown', outside));
</script>

<template>
    <div ref="root" data-slot="dropdown-menu" class="relative inline-flex" @keydown.esc="close(true)">
        <slot />
    </div>
</template>
