<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { provide, ref } from 'vue';
import { avatarLoaded } from '.';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
provide(avatarLoaded, ref(false));
</script>

<template>
    <span data-slot="avatar" :class="cn('relative flex size-8 shrink-0 overflow-hidden rounded-full', props.class)">
        <slot />
    </span>
</template>
