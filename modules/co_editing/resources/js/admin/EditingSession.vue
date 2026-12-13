<script setup lang="ts">
// Several people in one page (docs/features/co-editing.md). This joins the page's session, starts
// its document from the saved page when it's the first one in, and binds the form to it: title and
// excerpt merge as text, the body through the visual editor's Collaboration extension, the other
// fields as one value each. Changes go to the server (src/session_updates.rs), which passes them on
// over the page's presence channel; cursors and open block forms go browser to browser as whispers.
import type { Editor } from '@tiptap/core';
import Collaboration from '@tiptap/extension-collaboration';
import { usePage } from '@inertiajs/vue3';
import { Awareness, applyAwarenessUpdate, encodeAwarenessUpdate, removeAwarenessStates } from 'y-protocols/awareness';
import * as Y from 'yjs';
import { computed, inject, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { editorForm } from '@modules/pages/resources/js/admin/lib/editor-form';
import type { SharedEditing } from '@modules/pages/resources/js/admin/lib/shared-editing';
import { Carets, blockStorage, markBlock, openBlocks } from '@modules/co_editing/resources/js/admin/lib/carets';
import {
    FIELDS,
    REMOTE,
    RequestError,
    copy,
    fromBase64,
    replaceText,
    request,
    toBase64,
} from '@modules/co_editing/resources/js/admin/lib/document';
import LocalTime from '@/shared/components/LocalTime.vue';
import { useI18n } from '@/shared/i18n';
import { useConnectionStatus, usePresence } from '@/shared/realtime';
import { route } from '@/shared/routes';
import type { CmsPage, EditingSession, EditingSessionClaim, MarkdownPreview, SharedProps } from '@/shared/types';

const props = defineProps<{ page: CmsPage; data: { url: string } }>();
const emit = defineEmits<{ ready: [binding: SharedEditing]; fallback: []; save: [] }>();

type Form = Record<string, unknown> & {
    errors: Record<string, string | undefined>;
    clearErrors: (...fields: string[]) => void;
};
type SessionEvent = { session: number; update?: string | null; by?: string; base?: string; proposed?: boolean };
type AwarenessWhisper = { client: number; update: string };

const SEND_EVERY_MS = 150;
const CATCH_UP_EVERY_MS = 60_000;

const { t } = useI18n();
const toast = useToast();
const me = usePage<SharedProps>().props.auth.user;
const form = inject(editorForm) as unknown as Form;
const url = props.data.url;

const doc = new Y.Doc();
const awareness = new Awareness(doc);
const fragment = doc.getXmlFragment('body');
const fields = doc.getMap<unknown>('fields');

let sessionId = 0;
let editor: Editor | null = null;
let firstRendered = false;
let seedBody: string | null = null;
let seeding = false;
let live = false;
let publishAnyway = false;

const session = ref<EditingSession | null>(null);
const unsavedPrompt = ref(false);
const stale = ref(false);
const endedBy = ref<string | null>(null);
const problem = ref<string | null>(null);
const warning = ref(false);

// Awareness clients belong to the people the WebSocket server says sent them.
const clients = new Map<number, number>();

const { members, others, whisper } = usePresence<SessionEvent, AwarenessWhisper>(
    `pages.${props.page.id}`,
    me?.id,
    {
        SessionUpdated: (event) => onUpdated(event),
        SessionSaved: (event) => onSaved(event),
        SessionEnded: (event) => onEnded(event),
        // Saved some other way, perhaps: the session's answer says whether it's still current.
        PageSaved: () => setTimeout(() => void catchUp(), 1500),
    },
    {
        awareness: (payload: AwarenessWhisper, meta?: { user_id?: number | string }) => onAwareness(payload, meta),
    },
);

function personOf(client: number): { id: number; name: string } | null {
    const id = clients.get(client);
    const member = members.value.find((candidate) => candidate.id === id);
    return member ? { id: member.id, name: member.name } : null;
}

// --- Joining --------------------------------------------------------------------------------

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Opens the editor afresh, from the saved page and whatever session it has now. A full load: an
 * Inertia visit to the same page keeps this component, its document and the editor bound to it. */
function reloadPage(): void {
    window.location.reload();
}

async function start(): Promise<void> {
    try {
        for (let attempt = 0; attempt < 45; attempt++) {
            const joined = await request<EditingSession>('GET', url);
            sessionId = joined.id;
            session.value = joined;
            if (joined.seeded) return join(joined);
            if (joined.lockedBy) return emit('fallback');
            if (!joined.starting) {
                const claim = await request<EditingSessionClaim>('POST', url);
                if (claim.claimed) return seed();
            }
            // Someone else is starting the document from the saved page.
            await wait(1000);
        }
        emit('fallback');
    } catch (error) {
        if (error instanceof RequestError && error.status === 422) emit('fallback');
        else problem.value = t('The page couldn’t be shared. Reload to try again.');
    }
}

function join(joined: EditingSession): void {
    Y.applyUpdate(doc, fromBase64(joined.update), REMOTE);
    toForm();
    bind();
    live = true;
    emit('ready', binding);
    if (joined.changed) onStale(joined);
    else if (joined.unsaved.length) setTimeout(() => (unsavedPrompt.value = others.value.length === 0), 1500);
}

// The first one in makes the document from the saved page: the plain fields here, the body in the
// visual editor once it exists (`trySeed`), then checks it and sends it all as the start.
function seed(): void {
    seeding = true;
    doc.transact(() => {
        doc.getText('title').insert(0, props.page.title);
        doc.getText('excerpt').insert(0, props.page.excerpt ?? '');
        for (const key of FIELDS) fields.set(key, copy(key === 'slug' ? props.page.slug : form[key]));
    });
    toForm();
    seedBody = props.page.body;
    bind();
    live = true;
    emit('ready', binding);
}

function trySeed(): void {
    if (!editor || !firstRendered || seedBody === null) return;
    const markdown = seedBody;
    seedBody = null;
    editor.commands.setContent(markdown, { contentType: 'markdown' });
    void finishSeed(markdown, editor.getMarkdown());
}

async function finishSeed(original: string, written: string): Promise<void> {
    try {
        // The same check as the editor alone: the visual editor must keep the body as the site shows it.
        if (!(await renderedAlike(original, written))) {
            await request('DELETE', url, { id: sessionId }).catch(() => undefined);
            live = false;
            emit('fallback');
            return;
        }
        pending = [];
        await request('PUT', url, {
            id: sessionId,
            seed: toBase64(Y.encodeStateAsUpdate(doc)),
            version: props.page.updated_at,
        });
        seeding = false;
        schedule();
    } catch {
        // Saved or started by someone else meanwhile: start again from what's there now.
        reloadPage();
    }
}

async function renderedAlike(original: string, written: string): Promise<boolean> {
    if (original.trim() === written.trim()) return true;
    const render = async (body: string) =>
        (await request<MarkdownPreview>('POST', route('pages.admin.markdown_previews.store'), { body })).html;
    const squeeze = (html: string) => html.replace(/>\s+</g, '><').replace(/\s+/g, ' ').trim();
    return squeeze(await render(original)) === squeeze(await render(written));
}

// --- The form and the document ----------------------------------------------------------------

function toForm(): void {
    for (const key of ['title', 'excerpt'] as const) form[key] = doc.getText(key).toJSON();
    for (const key of FIELDS) if (fields.has(key)) form[key] = copy(fields.get(key));
}

function bind(): void {
    for (const key of ['title', 'excerpt'] as const) {
        const text = doc.getText(key);
        text.observe(() => {
            const value = text.toJSON();
            if (form[key] !== value) form[key] = value;
        });
        watch(
            () => form[key] as string | null,
            (value) => replaceText(text, value ?? ''),
        );
    }
    fields.observe((event) => {
        for (const key of event.keysChanged) {
            const value = fields.get(key);
            if (JSON.stringify(form[key]) !== JSON.stringify(value)) form[key] = copy(value);
        }
    });
    for (const key of FIELDS) {
        watch(
            () => JSON.stringify(form[key] ?? null),
            (json) => {
                if (JSON.stringify(fields.get(key) ?? null) !== json) fields.set(key, JSON.parse(json));
            },
        );
    }
}

const binding: SharedEditing = {
    extensions: [
        Collaboration.configure({
            fragment,
            onFirstRender: () => {
                firstRendered = true;
                trySeed();
            },
        }),
        Carets.configure({
            awareness,
            fragment,
            personOf,
            onEditor: (created) => {
                editor = created;
                const blocks = blockStorage(created);
                if (blocks) blocks.opened = (pos) => markBlock(created, awareness, fragment, pos);
                trySeed();
            },
        }),
    ],
    saveData() {
        const anyway = publishAnyway;
        publishAnyway = false;
        return { session: sessionId, publish_anyway: anyway };
    },
};

// --- Sending and receiving ----------------------------------------------------------------------

let pending: Uint8Array[] = [];
let timer: ReturnType<typeof setTimeout> | undefined;
let sending = false;

doc.on('update', (update: Uint8Array, origin: unknown) => {
    if (origin === REMOTE || !live) return;
    pending.push(update);
    schedule();
    refreshBlocks();
});

function schedule(delay = SEND_EVERY_MS): void {
    if (!timer) timer = setTimeout(() => void flush(), delay);
}

async function flush(): Promise<void> {
    timer = undefined;
    if (sending || seeding || !pending.length || endedBy.value !== null) return;
    const update = Y.mergeUpdates(pending);
    pending = [];
    sending = true;
    let retry = false;
    try {
        await request('POST', `${url}/updates`, { id: sessionId, update: toBase64(update) });
        problem.value = null;
    } catch (error) {
        if (error instanceof RequestError && error.status === 409) onEnded({ session: sessionId });
        else if (error instanceof RequestError && error.status === 422) {
            problem.value = Object.values(error.errors)[0] ?? null;
        } else {
            // Offline for a moment: keep it, and try again.
            pending.unshift(update);
            retry = true;
        }
    } finally {
        sending = false;
    }
    if (retry) schedule(2000);
    else if (pending.length) schedule();
}

function onUpdated(event: SessionEvent): void {
    if (event.session !== sessionId || !live) return;
    if (!event.update) return void catchUp();
    Y.applyUpdate(doc, fromBase64(event.update), REMOTE);
    refreshBlocks();
    // A change that builds on one this browser missed waits: fetch what's missing.
    if (doc.store.pendingStructs) void catchUp();
}

/** Fetches what this browser lacks and sends what the server lacks. */
async function catchUp(): Promise<void> {
    if (!live || seeding) return;
    try {
        const vector = toBase64(Y.encodeStateVector(doc));
        const joined = await request<EditingSession>('GET', `${url}?vector=${encodeURIComponent(vector)}`);
        if (joined.id !== sessionId || !joined.seeded) return onEnded({ session: sessionId });
        Y.applyUpdate(doc, fromBase64(joined.update), REMOTE);
        const lacking = Y.encodeStateAsUpdate(doc, fromBase64(joined.vector));
        if (lacking.length > 2) {
            pending.push(lacking);
            schedule();
        }
        session.value = joined;
        if (joined.changed) onStale(joined);
        refreshBlocks();
    } catch {
        // Tried again on the next event, reconnection or minute.
    }
}

function onSaved(event: SessionEvent): void {
    if (event.session !== sessionId) return;
    if (session.value && event.base) session.value = { ...session.value, base: event.base };
    if (event.by && event.by !== me?.name) {
        toast.add({
            title: event.proposed
                ? t(':name sent the page for approval.', { name: event.by })
                : t(':name saved the page.', { name: event.by }),
            icon: 'i-lucide-users',
            color: 'neutral',
        });
    }
    void catchUp();
}

function onEnded(event: SessionEvent): void {
    if (event.session !== sessionId) return;
    live = false;
    endedBy.value = event.by ?? '';
}

function onStale(joined: EditingSession): void {
    // Nothing unsaved: start again from the new version at once.
    if (!joined.unsaved.length) return void startAgain();
    stale.value = true;
}

async function startAgain(): Promise<void> {
    live = false;
    await request('DELETE', url, { id: sessionId }).catch(() => undefined);
    reloadPage();
}

function discard(): void {
    unsavedPrompt.value = false;
    void startAgain();
}

// --- Cursors and open block forms -----------------------------------------------------------------

let awarenessTimer: ReturnType<typeof setTimeout> | undefined;

function sendAwareness(): void {
    awarenessTimer = undefined;
    if (!live) return;
    whisper('awareness', { client: doc.clientID, update: toBase64(encodeAwarenessUpdate(awareness, [doc.clientID])) });
}

awareness.on('update', (_changes: unknown, origin: unknown) => {
    if (origin === 'local' && !awarenessTimer) awarenessTimer = setTimeout(sendAwareness, 80);
});
awareness.on('change', () => refreshBlocks());

function onAwareness(payload: AwarenessWhisper, meta?: { user_id?: number | string }): void {
    const userId = Number(meta?.user_id);
    if (!userId || typeof payload?.client !== 'number' || typeof payload.update !== 'string') return;
    const known = clients.get(payload.client);
    if (known !== undefined && known !== userId) return;
    clients.set(payload.client, userId);
    applyAwarenessUpdate(awareness, fromBase64(payload.update), 'remote');
}

// Someone who arrives gets everyone's cursor at once; someone who leaves takes theirs away.
watch(
    () => members.value.map((member) => member.id).join(','),
    () => {
        const present = new Set(members.value.map((member) => member.id));
        const gone = [...clients].filter(([, user]) => !present.has(user)).map(([client]) => client);
        if (gone.length) removeAwarenessStates(awareness, gone, 'remote');
        if (live) sendAwareness();
    },
);

// A timer rather than an animation frame, which a background tab never gets: the marks must be
// right when someone comes back to it.
let blocksTimer: ReturnType<typeof setTimeout> | undefined;

function refreshBlocks(): void {
    if (blocksTimer || !editor) return;
    blocksTimer = setTimeout(() => {
        blocksTimer = undefined;
        const blocks = editor ? blockStorage(editor) : undefined;
        if (editor && blocks) blocks.others.value = openBlocks(editor, awareness, fragment, personOf);
    }, 50);
}

// --- Saving -----------------------------------------------------------------------------------

const writers = computed(() => (session.value?.writers ?? []).filter((name) => name !== me?.name));

// The server refuses a save that would publish a writer's changes unless told to go ahead.
watch(
    () => form.errors.publish_anyway,
    (refused) => {
        if (!refused) return;
        warning.value = true;
        void catchUp();
    },
);

function goAhead(): void {
    warning.value = false;
    form.clearErrors('publish_anyway');
    publishAnyway = true;
    emit('save');
}

function cancel(): void {
    warning.value = false;
    form.clearErrors('publish_anyway');
}

// --- Life ---------------------------------------------------------------------------------------

const connection = useConnectionStatus();
watch(connection, (status, before) => {
    if (status === 'connected' && before !== 'connected') void catchUp();
});

let catchUpTimer: ReturnType<typeof setInterval> | undefined;

function leave(): void {
    if (pending.length && live && !seeding) {
        const update = Y.mergeUpdates(pending);
        pending = [];
        void request('POST', `${url}/updates`, { id: sessionId, update: toBase64(update) }).catch(() => undefined);
    }
}

onMounted(() => {
    void start();
    catchUpTimer = setInterval(() => void catchUp(), CATCH_UP_EVERY_MS);
    window.addEventListener('pagehide', leave);
});

onBeforeUnmount(() => {
    clearInterval(catchUpTimer);
    clearTimeout(timer);
    window.removeEventListener('pagehide', leave);
    leave();
    live = false;
    removeAwarenessStates(awareness, [doc.clientID], 'local');
    awareness.destroy();
    doc.destroy();
});

const unsavedNames = computed(() => (session.value?.unsaved ?? []).join(', '));
</script>

<template>
    <div class="mb-6 max-w-3xl space-y-3 empty:hidden">
        <UAlert
            v-if="endedBy !== null"
            color="warning"
            variant="subtle"
            icon="i-lucide-refresh-cw"
            :title="
                endedBy
                    ? t(':name started this page again from its saved version.', { name: endedBy })
                    : t('This editing session has ended.')
            "
            :description="t('Load the page to go on from the saved version.')"
            :actions="[{ label: t('Load the page'), color: 'warning', variant: 'solid', onClick: reloadPage }]"
            data-test="co-editing-ended"
        />
        <UAlert
            v-else-if="stale"
            color="warning"
            variant="subtle"
            icon="i-lucide-triangle-alert"
            :title="t('This page was saved some other way since you started.')"
            :description="
                t(
                    'Saving from here is refused until it’s sorted out. Copy what you need, then start again from the new version.',
                )
            "
            :actions="[
                { label: t('Keep editing'), color: 'neutral', variant: 'outline', onClick: () => (stale = false) },
                {
                    label: t('Start again from the new version'),
                    color: 'warning',
                    variant: 'solid',
                    onClick: startAgain,
                },
            ]"
            data-test="co-editing-stale"
        />
        <UAlert
            v-else-if="unsavedPrompt"
            color="info"
            variant="subtle"
            icon="i-lucide-history"
            data-test="co-editing-unsaved"
            :actions="[
                { label: t('Continue'), color: 'info', variant: 'solid', onClick: () => (unsavedPrompt = false) },
                { label: t('Discard them'), color: 'neutral', variant: 'outline', onClick: discard },
            ]"
        >
            <template #title>
                {{ t('Unsaved changes by :names', { names: unsavedNames }) }}
                (<LocalTime v-if="session" :value="session.changedAt" />)
            </template>
            <template #description>
                {{
                    t(
                        'They were kept when everyone left. Continue with them, or discard them to start from the saved page.',
                    )
                }}
            </template>
        </UAlert>
        <UAlert
            v-if="problem"
            color="error"
            variant="subtle"
            icon="i-lucide-circle-alert"
            :title="problem"
            data-test="co-editing-problem"
        />

        <UModal v-model:open="warning" :title="t('A writer is working in this page')" :dismissible="false">
            <template #body>
                <p class="text-sm">
                    {{
                        t('Working in it now: :names. Their changes need approval.', {
                            names: writers.join(', ') || t('a writer'),
                        })
                    }}
                </p>
                <p class="mt-2 text-sm text-muted">
                    {{
                        t(
                            'Publishing anyway puts their changes live too, and the audit log records it as your approval.',
                        )
                    }}
                </p>
            </template>
            <template #footer>
                <div class="flex w-full justify-end gap-2">
                    <UButton :label="t('Cancel')" color="neutral" variant="outline" @click="cancel" />
                    <UButton :label="t('Publish anyway')" color="warning" data-test="publish-anyway" @click="goAhead" />
                </div>
            </template>
        </UModal>
    </div>
</template>
