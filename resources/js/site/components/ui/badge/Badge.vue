<script setup lang="ts">
import type { PrimitiveProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import type { BadgeVariants } from '.';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { Primitive } from 'reka-ui';
import { badgeVariants } from '.';

// A <span> by default (reka's Primitive defaults to <div>): badges sit inside text and paragraphs,
// and a <div> inside a <p> is invalid HTML that breaks server-rendered pages when they hydrate.
const props = withDefaults(
    defineProps<
        PrimitiveProps & {
            variant?: BadgeVariants['variant'];
            class?: HTMLAttributes['class'];
        }
    >(),
    { as: 'span' },
);

const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <Primitive data-slot="badge" :class="cn(badgeVariants({ variant }), props.class)" v-bind="delegatedProps">
        <slot />
    </Primitive>
</template>
