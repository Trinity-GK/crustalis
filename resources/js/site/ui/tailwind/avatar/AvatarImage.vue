<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { inject } from 'vue';
import { avatarLoaded } from '.';

const props = defineProps<{ src: string; alt?: string; class?: HTMLAttributes['class'] }>();
const loaded = inject(avatarLoaded)!;
const shown = (ok: boolean) => (loaded.value = ok);
</script>

<template>
    <img
        v-show="loaded"
        data-slot="avatar-image"
        :src="src"
        :alt="alt ?? ''"
        :class="cn('aspect-square size-full object-cover', props.class)"
        @load="shown(true)"
        @error="shown(false)"
    />
</template>
