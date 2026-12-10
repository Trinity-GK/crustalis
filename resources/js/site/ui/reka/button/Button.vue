<script setup lang="ts">
import type { PrimitiveProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { Primitive } from 'reka-ui';

export interface ButtonProps extends PrimitiveProps {
    variant?: 'default' | 'destructive' | 'outline' | 'secondary' | 'ghost' | 'link';
    size?: 'default' | 'xs' | 'sm' | 'lg' | 'icon' | 'icon-xs' | 'icon-sm' | 'icon-lg';
    class?: HTMLAttributes['class'];
}

const props = withDefaults(defineProps<ButtonProps>(), { as: 'button', variant: 'default', size: 'default' });
</script>

<template>
    <Primitive
        data-slot="button"
        :data-variant="variant"
        :data-size="size"
        :as="as"
        :as-child="asChild"
        :class="['ui-button', props.class]"
    >
        <slot />
    </Primitive>
</template>
