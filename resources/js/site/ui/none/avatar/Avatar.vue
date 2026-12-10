<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { provide, ref } from 'vue';
import { avatarLoaded } from '.';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
provide(avatarLoaded, ref(false));
</script>

<template>
    <span data-slot="avatar" :class="cn('inline-flex overflow-hidden', props.class)">
        <slot />
    </span>
</template>
