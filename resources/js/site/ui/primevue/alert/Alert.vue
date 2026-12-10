<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import Message from 'primevue/message';

const props = withDefaults(defineProps<{ variant?: 'default' | 'destructive'; class?: HTMLAttributes['class'] }>(), {
    variant: 'default',
});
</script>

<template>
    <Message data-slot="alert" :severity="variant === 'destructive' ? 'error' : 'secondary'" :class="props.class">
        <div
            class="grid grid-cols-[0_1fr] items-start gap-y-0.5 has-[>svg]:grid-cols-[1rem_1fr] has-[>svg]:gap-x-3 [&>svg]:size-4 [&>svg]:translate-y-0.5"
        >
            <slot />
        </div>
    </Message>
</template>
