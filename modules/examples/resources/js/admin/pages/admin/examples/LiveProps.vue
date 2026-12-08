<script setup lang="ts">
import { router } from '@inertiajs/vue3';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';
import RealtimeNotice from '../../../components/RealtimeNotice.vue';
import { route } from '@/shared/routes';

// `clicks` is a live prop: the handler marks it with `.live(inertia::on(&ExampleClicked { .. }))`, so
// Inertia reloads just this prop whenever that event is broadcast. Nothing here knows about WebSockets.
defineProps<{ clicks: number }>();

function click(): void {
    router.post(route('examples.admin.clicks.store'), {}, { preserveScroll: true });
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
                'modules/examples/src/admin/clicks.rs         (lazy prop + .live(...), dispatching ExampleClicked)',
                'modules/examples/src/lib.rs                  (ExampleClicked, broadcast on private-examples)',
                'modules/examples/src/lib.rs                  (who may listen to examples)',
                'modules/examples/resources/js/admin/pages/admin/examples/LiveProps.vue',
            ]"
        />
    </div>
</template>
