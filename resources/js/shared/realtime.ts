/**
 * Live updates over WebSockets (Laravel Echo + Reverb), configured at runtime from the shared
 * `realtime` prop, so the same build works on every host. When broadcasting is off
 * (`BROADCAST_CONNECTION=log` locally), `realtime` is null and everything here quietly does nothing:
 * pages work, they just aren't live.
 *
 * Three ways to use it, from least to most code:
 *
 * 1. Live props (no frontend code): in the handler, `.live(inertia::on(&SomeEvent { .. })?)` on an
 *    `inertia::lazy` prop. The prop reloads by itself when the event is broadcast.
 * 2. `useRealtime(channel, event, callback)`: run code when an event arrives.
 * 3. `usePresence(channel)`: who else is on a presence channel, as a reactive list.
 */
import { echo as liveTransport } from '@inertiajs/vue3/echo';
import { socketId } from '@inertiajs/vue3';
import { configureEcho, echo, echoIsConfigured, useEcho, useEchoPresence, useEchoPublic } from '@laravel/echo-vue';
import { computed, onUnmounted, ref, type Ref } from 'vue';
import type { RealtimeClient } from '@/shared/generated/RealtimeClient';

export { useConnectionStatus } from '@laravel/echo-vue';

/** Configures Echo from the first page's props. Pass the result to `createInertiaApp({ live })`. */
export function startRealtime() {
    if (typeof document === 'undefined') return undefined;

    const client = initialProps()?.realtime as RealtimeClient | null | undefined;
    if (!client) return undefined;

    if (!echoIsConfigured()) {
        configureEcho({
            broadcaster: 'reverb',
            key: client.key,
            wsHost: client.host,
            wsPort: client.port,
            wssPort: client.port,
            forceTLS: client.tls,
            enabledTransports: ['ws', 'wss'],
            // Rust events broadcast under their plain struct name, like `ContentChanged`.
            namespace: false,
        });

        // Every Inertia request names this tab's socket, so `to_others()` broadcasts skip it.
        socketId.resolveUsing(() => echo().socketId());
    }

    return liveTransport();
}

export function realtimeEnabled() {
    return echoIsConfigured();
}

/**
 * Calls `callback` whenever `event` is broadcast on a private channel (like `staff`). Subscribes
 * when the component mounts and leaves when it unmounts.
 */
export function useRealtime<T>(channel: string, event: string, callback: (payload: T) => void) {
    if (!realtimeEnabled()) return;

    useEcho<T>(channel, event, callback);
}

/** The same for a public channel, which anyone may hear: never put private data on one. */
export function usePublicRealtime<T>(channel: string, event: string, callback: (payload: T) => void) {
    if (!realtimeEnabled()) return;

    useEchoPublic<T>(channel, event, callback);
}

export type Member = { id: number; name: string };

type Handlers<T> = Record<string, (payload: T) => void>;

/**
 * Who is on a presence channel right now (`pages.12`), and a way to hear its events. `others`
 * leaves out the current user, `members` includes them.
 *
 * Whispers are messages browsers send each other through the WebSocket server without touching the
 * app, for things like "is typing…": `whisper('typing', { name })` sends one, and the `whispers`
 * handlers receive the others' (never your own).
 */
export function usePresence<T = unknown, W = unknown>(
    channel: string,
    currentUserId: number | null | undefined,
    events: Handlers<T> = {},
    whispers: Handlers<W> = {},
) {
    const members: Ref<Member[]> = ref([]);
    const others = computed(() => members.value.filter((member) => member.id !== currentUserId));
    let whisper = (_name: string, _payload: W): void => {};

    if (!realtimeEnabled()) return { members, others, whisper };

    const { channel: presence } = useEchoPresence(channel);
    const joined = presence();

    joined
        .here((present: Member[]) => (members.value = present))
        .joining((member: Member) => {
            members.value = [...members.value.filter((other) => other.id !== member.id), member];
        })
        .leaving((member: Member) => {
            members.value = members.value.filter((other) => other.id !== member.id);
        });

    for (const [event, handler] of Object.entries(events)) {
        joined.listen(`.${event}`, handler);
    }
    for (const [name, handler] of Object.entries(whispers)) {
        joined.listenForWhisper(name, handler);
    }
    whisper = (name, payload) => void joined.whisper(name, payload as Record<string, unknown>);

    onUnmounted(() => {
        for (const [event, handler] of Object.entries(events)) {
            joined.stopListening(`.${event}`, handler);
        }
        for (const [name, handler] of Object.entries(whispers)) {
            joined.stopListeningForWhisper(name, handler);
        }
    });

    return { members, others, whisper };
}

function initialProps(): Record<string, unknown> | undefined {
    const element = document.querySelector('script[data-page][type="application/json"]');
    if (!element?.textContent) return undefined;

    try {
        return JSON.parse(element.textContent).props;
    } catch {
        return undefined;
    }
}
