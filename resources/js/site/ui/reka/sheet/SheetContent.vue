<script setup lang="ts">
import type { DialogContentEmits, DialogContentProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { DialogClose, DialogContent, DialogOverlay, DialogPortal, useForwardPropsEmits } from 'reka-ui';
import { styles } from '../styles';

defineOptions({ inheritAttrs: false });

const props = withDefaults(
    defineProps<DialogContentProps & { class?: HTMLAttributes['class']; side?: 'top' | 'right' | 'bottom' | 'left' }>(),
    { side: 'right' },
);
const emits = defineEmits<DialogContentEmits>();
const forwarded = useForwardPropsEmits(reactiveOmit(props, 'class', 'side'), emits);
</script>

<template>
    <DialogPortal>
        <DialogOverlay data-slot="sheet-overlay" :class="styles.sheetOverlay" />
        <DialogContent
            data-slot="sheet-content"
            :data-side="side"
            :class="cn(styles.sheetContent, styles.sheetSide[side], props.class)"
            v-bind="{ ...$attrs, ...forwarded }"
        >
            <slot />
            <DialogClose :class="styles.sheetClose">
                <Icon name="lucide:x" class="size-4" />
                <span class="sr-only">Close</span>
            </DialogClose>
        </DialogContent>
    </DialogPortal>
</template>
