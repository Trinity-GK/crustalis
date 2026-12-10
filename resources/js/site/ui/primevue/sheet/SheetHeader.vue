<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { styles } from '../styles';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
</script>

<template>
    <div data-slot="sheet-header" :class="cn(styles.sheetHeader, props.class)">
        <slot />
    </div>
</template>
