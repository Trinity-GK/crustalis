<script setup lang="ts">
import { computed } from 'vue';
import { useConnectionStatus } from '@/shared/realtime';

// The WebSocket connection's state, from Echo. Only rendered when live updates are on.
const status = useConnectionStatus();

const color = computed(() => {
    switch (status.value) {
        case 'connected':
            return 'success';
        case 'connecting':
        case 'reconnecting':
            return 'warning';
        default:
            return 'error';
    }
});
</script>

<template>
    <div>
        <UBadge :color="color" variant="subtle" icon="i-lucide-radio">WebSocket: {{ status }}</UBadge>
    </div>
</template>
