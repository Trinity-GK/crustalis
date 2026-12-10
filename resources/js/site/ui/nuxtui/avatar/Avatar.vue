<script setup lang="ts">
import type { AvatarRootProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { AvatarRoot } from 'reka-ui';

const props = defineProps<AvatarRootProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <AvatarRoot
        v-bind="delegatedProps"
        :class="[
            'inline-flex size-8 shrink-0 items-center justify-center overflow-hidden rounded-full bg-elevated align-middle select-none',
            props.class,
        ]"
    >
        <slot />
    </AvatarRoot>
</template>
