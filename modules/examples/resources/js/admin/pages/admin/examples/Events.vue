<script setup lang="ts">
import { useForm, usePage } from '@inertiajs/vue3';
import { ref } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';
import RealtimeNotice from '../../../components/RealtimeNotice.vue';
import { useRealtime } from '@/shared/realtime';
import { route } from '@/shared/routes';
import type { SharedProps } from '@/shared/types';
import LocalTime from '@/shared/components/LocalTime.vue';

type ExampleMessage = { from: string; text: string };
type Entry = ExampleMessage & { id: number; mine: boolean; at: Date };

const page = usePage<SharedProps>();
const feed = ref<Entry[]>([]);
let next = 0;

function add(message: ExampleMessage, mine: boolean): void {
    feed.value = [{ ...message, id: next++, mine, at: new Date() }, ...feed.value].slice(0, 20);
}

// Everyone else's messages arrive here. Ours don't: the server sends with to_others(), so we add our
// own as soon as the save succeeds instead.
useRealtime<ExampleMessage>('examples', 'ExampleMessage', (message) => add(message, false));

const form = useForm({ text: '', everyone: false });

function send(): void {
    const text = form.text;

    form.post(route('examples.admin.messages.store'), {
        preserveScroll: true,
        onSuccess: () => {
            if (!form.everyone) add({ from: page.props.auth.user?.name ?? '', text }, true);
            form.reset('text');
        },
    });
}
</script>

<template>
    <PageMeta title="Example: events" />
    <div class="max-w-2xl">
        <RealtimeNotice />
        <form class="flex flex-wrap items-start gap-3" @submit.prevent="send">
            <UFormField name="text" :error="form.errors.text ?? form.errors.everyone" class="min-w-64 flex-1">
                <UInput v-model="form.text" placeholder="Say something" class="w-full" maxlength="200" />
            </UFormField>
            <UButton type="submit" icon="i-lucide-send" label="Send" :loading="form.processing" />
            <UCheckbox
                v-if="page.props.auth.permissions.includes('examples.announce')"
                v-model="form.everyone"
                label="Send to the public site instead (anyone on /examples sees it)"
                class="basis-full"
            />
        </form>

        <ul class="mt-6 space-y-2">
            <li v-for="entry in feed" :key="entry.id" class="flex gap-3 rounded-md border border-default p-3 text-sm">
                <UAvatar :alt="entry.from" size="xs" />
                <div>
                    <p class="font-medium">
                        {{ entry.from }}
                        <span v-if="entry.mine" class="font-normal text-muted">(you)</span>
                    </p>
                    <p>{{ entry.text }}</p>
                </div>
                <LocalTime
                    :value="entry.at.toISOString()"
                    :options="{ timeStyle: 'medium' }"
                    class="ml-auto text-xs text-muted"
                />
            </li>
            <li v-if="feed.length === 0" class="text-sm text-muted">
                No messages yet. Open this page as another staff member and send one.
            </li>
        </ul>

        <ExampleSource
            :files="[
                'modules/examples/src/admin/messages.rs       (broadcast::event(..).to_others(), or a public event)',
                'modules/examples/src/lib.rs                  (ExampleMessage, ExampleAnnouncement)',
                'modules/examples/resources/js/admin/pages/admin/examples/Events.vue',
                'modules/examples/resources/js/admin/components/ConnectionBadge.vue (useConnectionStatus)',
            ]"
        />
    </div>
</template>
