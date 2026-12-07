<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '@/admin/components/examples/ExampleSource.vue';
import RealtimeNotice from '@/admin/components/examples/RealtimeNotice.vue';
import { route } from '@/shared/routes';

// `clicks` is a live prop: the handler marks it with `.live(inertia::on(&ExampleClicked { .. }))`, so
// Inertia reloads just this prop whenever that event is broadcast. Nothing here knows about WebSockets.
defineProps<{ clicks: number }>();

function click(): void {
    router.post(route('admin.examples.clicks.store'), {}, { preserveScroll: true });
}
</script>

<template>
    <PageMeta title="Example: live props" />
    <div class="max-w-2xl">
        <RealtimeNotice />
        <UCard>
            <p class="text-sm text-muted">Clicks, from anyone</p>
            <p class="my-3 text-5xl font-semibold tabular-nums">{{ clicks }}</p>
            <UButton icon="i-lucide-mouse-pointer-click" label="Click" @click="click" />
            <p class="mt-4 text-sm text-muted">
                Open this page in a second window (or as another user) and click there: this number follows.
            </p>
        </UCard>
        <ExampleSource
            :files="[
                'src/http/handlers/admin/examples/clicks.rs   (lazy prop + .live(...), dispatching ExampleClicked)',
                'src/events/mod.rs                            (ExampleClicked, broadcast on private-examples)',
                'src/routes/channels.rs                       (who may listen to examples)',
                'resources/js/admin/pages/admin/examples/LiveProps.vue',
            ]"
        />
    </div>
</template>
