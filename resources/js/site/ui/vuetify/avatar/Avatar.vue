<script setup lang="ts">
import type { HTMLAttributes } from 'vue';
import { AvatarRoot } from 'reka-ui';
import { VAvatar } from 'vuetify/components/VAvatar';

const props = defineProps<{ class?: HTMLAttributes['class'] }>();
</script>

<template>
    <VAvatar data-slot="avatar" variant="tonal" :class="props.class">
        <AvatarRoot class="contents">
            <slot />
        </AvatarRoot>
    </VAvatar>
</template>
