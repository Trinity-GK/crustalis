<script setup lang="ts">
import type { AvatarFallbackProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import { reactiveOmit } from '@vueuse/core';
import { AvatarFallback } from 'reka-ui';

const props = defineProps<AvatarFallbackProps & { class?: HTMLAttributes['class'] }>();
const delegatedProps = reactiveOmit(props, 'class');
</script>

<template>
    <AvatarFallback v-bind="delegatedProps" :class="['ui-avatar-fallback', props.class]">
        <slot />
    </AvatarFallback>
</template>
