<script setup lang="ts">
import { realtimeEnabled } from '@/shared/realtime';
import ConnectionBadge from '@/admin/components/examples/ConnectionBadge.vue';

// Live examples need a WebSocket server; say how to start one when there isn't.
const enabled = realtimeEnabled();
</script>

<template>
    <ConnectionBadge v-if="enabled" class="mb-4" />
    <UAlert
        v-else
        class="mb-4"
        color="neutral"
        variant="subtle"
        icon="i-lucide-plug-zap"
        title="Live updates are off"
        description="Set BROADCAST_CONNECTION=reverb and the three REVERB_APP_* values in .env, then run npm run dev:reverb next to npm run dev. The page still works; it just won't update by itself."
    />
</template>
