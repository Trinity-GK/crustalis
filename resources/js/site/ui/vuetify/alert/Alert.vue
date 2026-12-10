<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { VAlert } from 'vuetify/components/VAlert';

const props = withDefaults(defineProps<{ variant?: 'default' | 'destructive'; class?: HTMLAttributes['class'] }>(), {
    variant: 'default',
});
</script>

<template>
    <VAlert
        data-slot="alert"
        variant="tonal"
        :class="[variant === 'destructive' ? 'text-destructive' : 'text-foreground', props.class]"
    >
        <div
            class="grid grid-cols-[0_1fr] items-start gap-y-0.5 has-[>svg]:grid-cols-[1.25rem_1fr] has-[>svg]:gap-x-4 [&>svg]:size-5"
        >
            <slot />
        </div>
    </VAlert>
</template>
