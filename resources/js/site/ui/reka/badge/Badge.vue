<script setup lang="ts">
import type { PrimitiveProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { Primitive } from 'reka-ui';

const props = withDefaults(
    defineProps<
        PrimitiveProps & {
            variant?: 'default' | 'secondary' | 'destructive' | 'outline';
            class?: HTMLAttributes['class'];
        }
    >(),
    { as: 'span', variant: 'default' },
);
</script>

<template>
    <Primitive
        data-slot="badge"
        :data-variant="variant"
        :as="as"
        :as-child="asChild"
        :class="['ui-badge', props.class]"
    >
        <slot />
    </Primitive>
</template>
