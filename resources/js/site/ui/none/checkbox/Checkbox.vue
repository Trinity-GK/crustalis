<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
const checked = defineModel<boolean>({ default: false });
</script>

<template>
    <input v-model="checked" type="checkbox" data-slot="checkbox" :class="cn(props.class)" />
</template>
