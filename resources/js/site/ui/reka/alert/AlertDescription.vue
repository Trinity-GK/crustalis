<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { styles } from '../styles';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
</script>

<template>
    <div data-slot="alert-description" :class="cn(styles.alertDescription, props.class)">
        <slot />
    </div>
</template>
