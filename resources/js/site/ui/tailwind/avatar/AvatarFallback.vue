<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { inject } from 'vue';
import { avatarLoaded } from '.';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
const loaded = inject(avatarLoaded)!;
</script>

<template>
    <span
        v-if="!loaded"
        data-slot="avatar-fallback"
        :class="cn('bg-muted flex size-full items-center justify-center rounded-full', props.class)"
    >
        <slot />
    </span>
</template>
