<script setup lang="ts">
import { router, usePage } from '@inertiajs/vue3';
import { useEventListener } from '@vueuse/core';
import { computed, nextTick, ref, useTemplateRef, watch } from 'vue';
import { useI18n } from '@/shared/i18n';
import { route } from '@/shared/routes';
import type { AssistantConversationView } from '@/shared/types';

// The assistant in the admin's top bar, on every page (modules/assistant/src/conversations.rs). It
// sends what the person writes, with the page they're on, and shows the answer, the tools it used,
// and any change waiting for their approval. The layout stays mounted between pages, so the
// conversation does too; its id is kept for the tab, so a reload picks it up again.
type Props = { ready?: boolean; workflows?: { id: number; name: string }[] };

const page = usePage();
const { t } = useI18n();

const assistant = computed(() => page.props.modules.assistant as Props | undefined);
const stored = `assistant.conversation.${page.props.auth.user?.id ?? 0}`;

const open = ref(false);
const text = ref('');
const conversation = ref<AssistantConversationView | null>(null);
const busy = ref(false);
const error = ref('');
const list = useTemplateRef<HTMLElement>('list');

const examples = computed(() => [
    t('Which drafts haven’t been changed in a month?'),
    t('Write a search description for this page'),
    t('Find images without alt text'),
]);

async function call(
    method: 'GET' | 'POST' | 'DELETE',
    url: string,
    body?: object,
): Promise<AssistantConversationView | null> {
    const headers: Record<string, string> = { Accept: 'application/json', 'X-Requested-With': 'XMLHttpRequest' };
    const token = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]*)/)?.[1];
    if (token) headers['X-XSRF-TOKEN'] = decodeURIComponent(token);
    const init: RequestInit = { method, headers, credentials: 'same-origin' };
    if (body) {
        headers['Content-Type'] = 'application/json';
        init.body = JSON.stringify(body);
    }
    const response = await fetch(url, init);
    if (response.status === 204) return null;
    const answer = (await response.json().catch(() => ({}))) as {
        errors?: Record<string, string | string[]>;
        message?: string;
    };
    if (!response.ok) {
        const first = Object.values(answer.errors ?? {})[0];
        throw new Error(
            (Array.isArray(first) ? first[0] : first) ??
                (response.status === 429 ? t('Too many requests. Wait a minute.') : t('Something went wrong.')),
        );
    }
    return answer as AssistantConversationView;
}

// Where the person is, so "this page" means something to the assistant.
function here(): { path: string; page_title: string } {
    return { path: window.location.pathname, page_title: document.title.slice(0, 255) };
}

async function run(
    request: () => Promise<AssistantConversationView | null>,
    after?: () => Promise<void>,
): Promise<void> {
    busy.value = true;
    error.value = '';
    try {
        const answer = await request();
        if (answer) {
            conversation.value = answer;
            sessionStorage.setItem(stored, String(answer.id));
            if (answer.changed) router.reload();
        }
    } catch (failure) {
        error.value = (failure as Error).message;
        await after?.();
    } finally {
        busy.value = false;
    }
}

// The conversation keeps a message the provider didn't answer; show it as it stands.
async function reload(): Promise<void> {
    if (!conversation.value) return;
    const answer = await call(
        'GET',
        route('assistant.conversations.show', { assistant_conversation: conversation.value.id }),
    ).catch(() => null);
    if (answer) conversation.value = answer;
}

function send(message: { text?: string; workflow_id?: number }): void {
    if (busy.value) return;
    const body = { ...message, ...here() };
    const id = conversation.value?.id;
    text.value = '';
    void run(
        () =>
            id
                ? call('POST', route('assistant.conversations.messages.store', { assistant_conversation: id }), body)
                : call('POST', route('assistant.conversations.store'), body),
        reload,
    );
}

function submit(): void {
    if (text.value.trim()) send({ text: text.value.trim() });
}

function confirm(approve: boolean): void {
    const id = conversation.value?.id;
    if (!id || busy.value) return;
    void run(
        () =>
            call('POST', route('assistant.conversations.confirmations.store', { assistant_conversation: id }), {
                approve,
                ...here(),
            }),
        reload,
    );
}

function fresh(): void {
    conversation.value = null;
    error.value = '';
    sessionStorage.removeItem(stored);
}

function forget(): void {
    const id = conversation.value?.id;
    if (!id) return;
    fresh();
    void call('DELETE', route('assistant.conversations.destroy', { assistant_conversation: id })).catch(() => null);
}

function enter(event: KeyboardEvent): void {
    if (event.shiftKey || event.isComposing) return;
    event.preventDefault();
    submit();
}

function argumentsOf(values: Record<string, unknown>): string {
    const json = JSON.stringify(values, null, 2);
    return json.length > 1200 ? `${json.slice(0, 1200)}…` : json;
}

watch(open, async (isOpen) => {
    if (!isOpen || conversation.value) return;
    const id = Number(sessionStorage.getItem(stored));
    if (!id) return;
    const answer = await call('GET', route('assistant.conversations.show', { assistant_conversation: id })).catch(
        () => null,
    );
    if (answer) conversation.value = answer;
    else sessionStorage.removeItem(stored);
});

watch(
    () => [conversation.value?.messages.length, busy.value, open.value],
    async () => {
        await nextTick();
        list.value?.scrollTo({ top: list.value.scrollHeight });
    },
);

useEventListener('keydown', (event: KeyboardEvent) => {
    if (assistant.value?.ready && (event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'j') {
        event.preventDefault();
        open.value = !open.value;
    }
});
</script>

<template>
    <USlideover
        v-if="assistant?.ready"
        v-model:open="open"
        :title="t('Assistant')"
        :description="t('Ask in your own words. Nothing changes until you approve it.')"
        :ui="{ content: 'max-w-lg', body: 'flex flex-col p-0 sm:p-0' }"
    >
        <UTooltip :text="t('Assistant')" :kbds="['meta', 'J']">
            <UButton icon="i-lucide-sparkles" color="neutral" variant="ghost" :aria-label="t('Assistant')" />
        </UTooltip>

        <template #actions>
            <UButton
                v-if="conversation"
                icon="i-lucide-square-pen"
                color="neutral"
                variant="ghost"
                size="sm"
                :label="t('New chat')"
                @click="fresh"
            />
            <UButton
                v-if="conversation"
                icon="i-lucide-trash-2"
                color="neutral"
                variant="ghost"
                size="sm"
                :aria-label="t('Delete this conversation')"
                @click="forget"
            />
        </template>

        <template #body>
            <div ref="list" class="min-h-0 flex-1 space-y-3 overflow-y-auto p-4" aria-live="polite">
                <template v-if="!conversation">
                    <p class="text-sm text-muted">
                        {{ t('It works with your permissions, through the same tools AI assistants use over MCP.') }}
                    </p>
                    <div v-if="assistant.workflows?.length" class="space-y-2">
                        <p class="text-xs font-medium tracking-wide text-muted uppercase">{{ t('Workflows') }}</p>
                        <div class="flex flex-wrap gap-2">
                            <UButton
                                v-for="workflow in assistant.workflows"
                                :key="workflow.id"
                                :label="workflow.name"
                                icon="i-lucide-play"
                                color="neutral"
                                variant="subtle"
                                size="sm"
                                :disabled="busy"
                                @click="send({ workflow_id: workflow.id })"
                            />
                        </div>
                    </div>
                    <div class="space-y-2">
                        <p class="text-xs font-medium tracking-wide text-muted uppercase">{{ t('Try') }}</p>
                        <button
                            v-for="example in examples"
                            :key="example"
                            type="button"
                            class="block w-full rounded-md border border-default px-3 py-2 text-start text-sm hover:bg-elevated"
                            :disabled="busy"
                            @click="send({ text: example })"
                        >
                            {{ example }}
                        </button>
                    </div>
                </template>

                <template v-for="(message, index) in conversation?.messages ?? []" :key="index">
                    <div v-if="message.kind === 'user'" class="flex justify-end">
                        <p
                            class="max-w-[85%] rounded-lg bg-primary px-3 py-2 text-sm whitespace-pre-wrap text-inverted"
                        >
                            {{ message.text }}
                        </p>
                    </div>
                    <p
                        v-else-if="message.kind === 'step'"
                        class="flex items-center gap-1.5 text-xs"
                        :class="message.failed ? 'text-warning' : 'text-muted'"
                    >
                        <UIcon :name="message.failed ? 'i-lucide-circle-alert' : 'i-lucide-check'" class="size-3.5" />
                        {{ message.title }}
                    </p>
                    <p v-else class="text-sm whitespace-pre-wrap text-highlighted">{{ message.text }}</p>
                </template>

                <UCard v-if="conversation?.pending.length" :ui="{ body: 'space-y-3 sm:p-4' }">
                    <p class="text-sm font-medium text-highlighted">
                        {{ t('Approve these changes?') }}
                    </p>
                    <details v-for="(change, index) in conversation.pending" :key="index" class="text-sm">
                        <summary class="cursor-pointer" :class="change.removes ? 'text-error' : ''">
                            {{ change.title }}
                        </summary>
                        <pre
                            class="mt-1 max-h-48 overflow-auto rounded bg-elevated p-2 text-xs break-words whitespace-pre-wrap"
                            >{{ argumentsOf(change.arguments) }}</pre>
                    </details>
                    <div class="flex gap-2">
                        <UButton :label="t('Approve')" icon="i-lucide-check" :loading="busy" @click="confirm(true)" />
                        <UButton
                            :label="t('Decline')"
                            color="neutral"
                            variant="outline"
                            :disabled="busy"
                            @click="confirm(false)"
                        />
                    </div>
                </UCard>

                <p v-if="busy" class="flex items-center gap-2 text-sm text-muted">
                    <UIcon name="i-lucide-loader-circle" class="size-4 animate-spin" />
                    {{ t('Working…') }}
                </p>
                <UAlert v-if="error" color="error" variant="subtle" :description="error" />
            </div>

            <form class="flex items-end gap-2 border-t border-default p-3" @submit.prevent="submit">
                <UTextarea
                    v-model="text"
                    class="flex-1"
                    :rows="1"
                    autoresize
                    :maxrows="6"
                    maxlength="10000"
                    :placeholder="t('Ask the assistant…')"
                    :aria-label="t('Message')"
                    @keydown.enter="enter"
                />
                <UButton
                    type="submit"
                    icon="i-lucide-arrow-up"
                    :aria-label="t('Send')"
                    :disabled="busy || !text.trim()"
                />
            </form>
        </template>
    </USlideover>
</template>
