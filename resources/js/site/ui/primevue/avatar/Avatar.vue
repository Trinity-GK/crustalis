<script setup lang="ts">
import type { AvatarRootProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { AvatarRoot } from 'reka-ui';

const props = defineProps<AvatarRootProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <AvatarRoot v-bind="delegatedProps" :class="['p-avatar p-avatar-circle overflow-hidden', props.class]">
        <slot />
    </AvatarRoot>
</template>
