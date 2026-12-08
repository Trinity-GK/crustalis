<script setup lang="ts">
import { useHttp, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onMounted, onUnmounted, ref, useTemplateRef } from 'vue';
import PageMeta from '@/admin/components/PageMeta.vue';
import ExampleSource from '../../../components/ExampleSource.vue';
import RealtimeNotice from '../../../components/RealtimeNotice.vue';
import LocalTime from '@/shared/components/LocalTime.vue';
import { usePresence } from '@/shared/realtime';
import { route } from '@/shared/routes';
import type { ChatMessage, SharedProps } from '@/shared/types';

const props = defineProps<{ messages: ChatMessage[] }>();

const page = usePage<SharedProps>();
const me = page.props.auth.user;

// The history arrives as a prop; after that the list grows from the server's answers (our own
// messages) and from broadcasts (everyone else's).
const messages = ref<ChatMessage[]>([...props.messages]);
const list = useTemplateRef<HTMLElement>('list');

async function add(message: ChatMessage): Promise<void> {
    if (messages.value.some((existing) => existing.id === message.id)) return;

    messages.value = [...messages.value, message].slice(-50);
    stopTyping(message.userId);

    await nextTick();
    list.value?.scrollTo({ top: list.value.scrollHeight, behavior: 'smooth' });
}

// --- Who's typing: whispers between browsers, never stored or sent through the app. --------------

// Whispers go browser to browser unchecked, so only the id is taken from one, and the name shown
// is the one the server vouched for when that person joined.
type Typing = { id: number };
const typing = ref<Record<number, { name: string; until: number }>>({});
const now = ref(Date.now());

function stopTyping(id: number): void {
    const rest = { ...typing.value };
    delete rest[id];
    typing.value = rest;
}

const typingLine = computed(() => {
    const names = Object.values(typing.value)
        .filter((entry) => entry.until > now.value)
        .map((entry) => entry.name);

    if (names.length === 0) return '';
    if (names.length === 1) return `${names[0]} is typing…`;
    return `${names.slice(0, -1).join(', ')} and ${names.at(-1)} are typing…`;
});

const { members, whisper } = usePresence<{ message: ChatMessage }, Typing>(
    'examples.chat',
    me?.id,
    { ExampleChatMessage: ({ message }) => void add(message) },
    { typing: ({ id }) => noteTyping(id) },
);

function noteTyping(id: number): void {
    const member = members.value.find((member) => member.id === id && member.id !== me?.id);
    if (!member) return;

    typing.value = { ...typing.value, [id]: { name: member.name, until: Date.now() + 3000 } };
}

let lastWhisper = 0;
function announceTyping(): void {
    if (!me || Date.now() - lastWhisper < 1000) return;

    lastWhisper = Date.now();
    whisper('typing', { id: me.id });
}

// --- Sending: a typed JSON request; the answer is the saved message. -----------------------------

const draft = useHttp<{ text: string }, ChatMessage>('post', route('examples.admin.chat.store'), { text: '' });

async function send(): Promise<void> {
    if (!draft.text.trim() || draft.processing) return;

    const message = await draft.submit();
    draft.text = '';
    await add(message);
}

let timer: ReturnType<typeof setInterval> | undefined;
onMounted(() => {
    list.value?.scrollTo({ top: list.value.scrollHeight });
    timer = setInterval(() => (now.value = Date.now()), 500);
});
onUnmounted(() => clearInterval(timer));
</script>

<template>
    <PageMeta title="Example: chat" />
    <div class="max-w-4xl">
        <RealtimeNotice />

        <div class="grid gap-4 md:grid-cols-[1fr_14rem]">
            <UCard :ui="{ body: 'p-0 sm:p-0' }">
                <div ref="list" class="h-[55vh] space-y-3 overflow-y-auto p-4">
                    <p v-if="messages.length === 0" class="py-10 text-center text-sm text-muted">
                        No messages yet. Say hello, then open this page as another staff member.
                    </p>
                    <div
                        v-for="message in messages"
                        :key="message.id"
                        class="flex gap-2"
                        :class="message.userId === me?.id ? 'flex-row-reverse' : ''"
                    >
                        <UAvatar :alt="message.name" size="sm" class="mt-5 shrink-0" />
                        <div class="max-w-[75%]" :class="message.userId === me?.id ? 'text-right' : ''">
                            <p class="mb-1 text-xs text-muted">
                                {{ message.userId === me?.id ? 'You' : message.name }} ·
                                <LocalTime :value="message.sentAt" :options="{ timeStyle: 'short' }" />
                            </p>
                            <p
                                class="inline-block rounded-lg px-3 py-2 text-left text-sm break-words whitespace-pre-wrap"
                                :class="message.userId === me?.id ? 'bg-primary text-inverted' : 'bg-elevated'"
                            >
                                {{ message.text }}
                            </p>
                        </div>
                    </div>
                </div>

                <form class="border-t border-default p-3" @submit.prevent="send">
                    <p class="mb-1 h-4 text-xs text-muted">{{ typingLine }}</p>
                    <div class="flex items-start gap-2">
                        <UFormField name="text" :error="draft.errors.text" class="flex-1">
                            <UInput
                                v-model="draft.text"
                                placeholder="Write a message"
                                class="w-full"
                                maxlength="500"
                                autocomplete="off"
                                @input="announceTyping"
                            />
                        </UFormField>
                        <UButton type="submit" icon="i-lucide-send" label="Send" :loading="draft.processing" />
                    </div>
                </form>
            </UCard>

            <UCard>
                <p class="mb-3 text-sm font-medium">Online ({{ members.length }})</p>
                <ul class="space-y-2 text-sm">
                    <li v-for="member in members" :key="member.id" class="flex items-center gap-2">
                        <span class="size-2 rounded-full bg-success" />
                        {{ member.name }}
                        <span v-if="member.id === me?.id" class="text-muted">(you)</span>
                    </li>
                </ul>
            </UCard>
        </div>

        <ExampleSource
            :files="[
                'modules/examples/src/admin/chat.rs           (history in the cache, broadcast with to_others())',
                'modules/examples/src/lib.rs                  (ExampleChatMessage, on presence-examples.chat)',
                'modules/examples/src/lib.rs                  (who may join examples.chat)',
                'resources/js/shared/realtime.ts              (usePresence: members, events and whispers)',
                'modules/examples/resources/js/admin/pages/admin/examples/Chat.vue',
            ]"
        />
    </div>
</template>
