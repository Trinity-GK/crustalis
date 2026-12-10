<script setup lang="ts">
import type { AvatarImageProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { AvatarImage } from 'reka-ui';

const props = defineProps<AvatarImageProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <AvatarImage v-bind="delegatedProps" :class="['size-full rounded-[inherit] object-cover', props.class]">
        <slot />
    </AvatarImage>
</template>
