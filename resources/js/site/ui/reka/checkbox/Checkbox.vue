<script setup lang="ts">
import type { CheckboxRootEmits, CheckboxRootProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import { reactiveOmit } from '@vueuse/core';
import { CheckboxRoot, useForwardPropsEmits } from 'reka-ui';

const props = defineProps<CheckboxRootProps & { class?: HTMLAttributes['class'] }>();
const emits = defineEmits<CheckboxRootEmits>();
const forwarded = useForwardPropsEmits(reactiveOmit(props, 'class'), emits);
</script>

<template>
    <!-- Not reka's CheckboxIndicator: it renders an inline style, which the CSP refuses in server-rendered HTML. -->
    <CheckboxRoot v-slot="{ state }" data-slot="checkbox" v-bind="forwarded" :class="['ui-checkbox', props.class]">
        <span
            v-if="state !== false"
            :data-state="state === true ? 'checked' : 'indeterminate'"
            class="ui-checkbox-indicator pointer-events-none"
        >
            <Icon name="lucide:check" class="size-3.5" />
        </span>
    </CheckboxRoot>
</template>
