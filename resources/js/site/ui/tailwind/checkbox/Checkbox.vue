<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
const checked = defineModel<boolean>({ default: false });
</script>

<template>
    <input
        v-model="checked"
        type="checkbox"
        data-slot="checkbox"
        :class="cn('peer accent-primary size-4 shrink-0 disabled:cursor-not-allowed disabled:opacity-50', props.class)"
    />
</template>
