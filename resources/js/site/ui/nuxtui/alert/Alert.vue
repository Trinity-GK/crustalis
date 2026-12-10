<script setup lang="ts">
import type { HTMLAttributes } from 'vue';

// Nuxt UI's UAlert takes its title and text as props; this keeps the shared AlertTitle/AlertDescription
// children and gives them the same look (its "subtle" variant).
const props = withDefaults(defineProps<{ variant?: 'default' | 'destructive'; class?: HTMLAttributes['class'] }>(), {
    variant: 'default',
});
</script>

<template>
    <div
        data-slot="alert"
        role="alert"
        :class="[
            'grid w-full grid-cols-[0_1fr] items-start gap-y-0.5 rounded-lg p-4 text-sm ring ring-inset has-[>svg]:grid-cols-[1.25rem_1fr] has-[>svg]:gap-x-2.5 [&>svg]:size-5',
            variant === 'destructive'
                ? 'bg-error/10 text-error ring-error/25'
                : 'bg-elevated/50 text-default ring-accented',
            props.class,
        ]"
    >
        <slot />
    </div>
</template>
