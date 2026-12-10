<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { cn } from 'cn';
import { styles } from '../styles';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
</script>

<template>
    <p data-slot="card-description" :class="cn(styles.cardDescription, props.class)">
        <slot />
    </p>
</template>
