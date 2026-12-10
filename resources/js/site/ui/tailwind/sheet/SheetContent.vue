<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import { cn } from 'cn';
import { inject, onMounted, ref, watch } from 'vue';
import { sheetContext } from '.';

// A native <dialog>: showModal() gives the backdrop, focus trap and Escape for free.
const props = withDefaults(
    defineProps<{ side?: 'top' | 'right' | 'bottom' | 'left'; class?: HTMLAttributes['class'] }>(),
    { side: 'right' },
);
const sheet = inject(sheetContext)!;
const dialog = ref<HTMLDialogElement>();

const sides = {
    right: 'inset-y-0 right-0 left-auto h-dvh w-3/4 border-l sm:max-w-sm',
    left: 'inset-y-0 left-0 right-auto h-dvh w-3/4 border-r sm:max-w-sm',
    top: 'inset-x-0 top-0 bottom-auto w-full border-b',
    bottom: 'inset-x-0 bottom-0 top-auto w-full border-t',
};

onMounted(() =>
    watch(
        sheet.open,
        (open) => {
            if (open && !dialog.value?.open) dialog.value?.showModal();
            if (!open && dialog.value?.open) dialog.value.close();
        },
        { immediate: true },
    ),
);

/** A click on the backdrop lands on the dialog itself. */
function backdrop(event: MouseEvent) {
    if (event.target === dialog.value) sheet.open.value = false;
}
</script>

<template>
    <dialog
        ref="dialog"
        data-slot="sheet-content"
        :aria-labelledby="sheet.titleId"
        :class="
            cn(
                'bg-background text-foreground fixed m-0 max-h-none max-w-none flex-col gap-4 p-0 shadow-lg backdrop:bg-black/60 open:flex',
                sides[side],
                props.class,
            )
        "
        @close="sheet.open.value = false"
        @click="backdrop"
    >
        <slot />
        <button
            type="button"
            class="focus:ring-ring absolute top-4 right-4 rounded-xs opacity-70 transition-opacity hover:opacity-100 focus:ring-2 focus:outline-hidden"
            @click="sheet.open.value = false"
        >
            <Icon name="lucide:x" class="size-4" />
            <span class="sr-only">Close</span>
        </button>
    </dialog>
</template>
