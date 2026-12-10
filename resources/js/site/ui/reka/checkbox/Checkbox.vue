<script setup lang="ts">
import type { CheckboxRootEmits, CheckboxRootProps } from 'reka-ui';
import type { HTMLAttributes } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import { reactiveOmit } from '@vueuse/core';
import { CheckboxIndicator, CheckboxRoot, useForwardPropsEmits } from 'reka-ui';

const props = defineProps<CheckboxRootProps & { class?: HTMLAttributes['class'] }>();
const emits = defineEmits<CheckboxRootEmits>();
const forwarded = useForwardPropsEmits(reactiveOmit(props, 'class'), emits);
</script>

<template>
    <CheckboxRoot data-slot="checkbox" v-bind="forwarded" :class="['ui-checkbox', props.class]">
        <CheckboxIndicator class="ui-checkbox-indicator">
            <Icon name="lucide:check" class="size-3.5" />
        </CheckboxIndicator>
    </CheckboxRoot>
</template>
