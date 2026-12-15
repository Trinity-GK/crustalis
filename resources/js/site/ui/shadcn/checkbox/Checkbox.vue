<script setup lang="ts">
import type { CheckboxRootEmits, CheckboxRootProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import { reactiveOmit } from '@vueuse/core';
import { cn } from 'cn';
import { CheckboxRoot, useForwardPropsEmits } from 'reka-ui';

const props = defineProps<CheckboxRootProps & { class?: HTMLAttributes['class'] }>();
const emits = defineEmits<CheckboxRootEmits>();

const delegatedProps = reactiveOmit(props, 'class');

const forwarded = useForwardPropsEmits(delegatedProps, emits);
</script>

<template>
    <!-- Not reka's CheckboxIndicator: it renders an inline style, which the CSP refuses in server-rendered HTML. -->
    <CheckboxRoot
        v-slot="slotProps"
        data-slot="checkbox"
        v-bind="forwarded"
        :class="
            cn(
                'peer border-input data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground data-[state=checked]:border-primary focus-visible:border-ring focus-visible:ring-ring/50 aria-invalid:ring-destructive/20 dark:aria-invalid:ring-destructive/40 aria-invalid:border-destructive size-4 shrink-0 rounded-[4px] border shadow-xs transition-shadow outline-none focus-visible:ring-3 disabled:cursor-not-allowed disabled:opacity-50',
                props.class,
            )
        "
    >
        <span
            v-if="slotProps.state !== false"
            data-slot="checkbox-indicator"
            :data-state="slotProps.state === true ? 'checked' : 'indeterminate'"
            class="pointer-events-none grid place-content-center text-current transition-none"
        >
            <slot v-bind="slotProps">
                <Icon name="lucide:check" class="size-3.5" />
            </slot>
        </span>
    </CheckboxRoot>
</template>
