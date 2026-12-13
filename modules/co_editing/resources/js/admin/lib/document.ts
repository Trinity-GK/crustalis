// The shared document in the browser: how it travels (base64 over JSON), how the form's plain
// fields map onto it, and requests to the session's routes (src/sessions.rs).
import { echo, echoIsConfigured } from '@laravel/echo-vue';
import * as Y from 'yjs';

/** The origin of changes that came from the server, which aren't sent back. */
export const REMOTE = 'co-editing:remote';

/** Form fields that are one value each: the last change wins. Title and excerpt merge as text. */
export const FIELDS = [
    'slug',
    'status',
    'published_at',
    'parent_id',
    'tags',
    'seo_title',
    'seo_description',
    'seo_image_id',
    'noindex',
    'fields',
] as const;

export function toBase64(bytes: Uint8Array): string {
    let binary = '';
    for (let at = 0; at < bytes.length; at += 0x8000) {
        binary += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
    }
    return btoa(binary);
}

export function fromBase64(text: string): Uint8Array {
    const binary = atob(text);
    const bytes = new Uint8Array(binary.length);
    for (let at = 0; at < binary.length; at++) bytes[at] = binary.charCodeAt(at);
    return bytes;
}

/** Makes `text` read `next` with the smallest change, so others' typing elsewhere in it survives. */
export function replaceText(text: Y.Text, next: string): void {
    const current = text.toJSON();
    if (current === next) return;

    let start = 0;
    while (start < current.length && start < next.length && current[start] === next[start]) start++;
    let end = 0;
    while (
        end < current.length - start &&
        end < next.length - start &&
        current[current.length - 1 - end] === next[next.length - 1 - end]
    ) {
        end++;
    }

    text.doc?.transact(() => {
        if (current.length - start - end > 0) text.delete(start, current.length - start - end);
        const inserted = next.slice(start, next.length - end);
        if (inserted) text.insert(start, inserted);
    });
}

/** A JSON copy, so the form and the document never share an object. */
export function copy<T>(value: T): T {
    return value === undefined ? value : (JSON.parse(JSON.stringify(value)) as T);
}

export class RequestError extends Error {
    constructor(
        public status: number,
        public errors: Record<string, string>,
    ) {
        super(Object.values(errors)[0] ?? `Request failed with status ${status}`);
    }
}

/** A JSON request to the session's routes, with the session cookie's XSRF token and this tab's socket. */
export async function request<T>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', url: string, body?: unknown): Promise<T> {
    const headers: Record<string, string> = {
        Accept: 'application/json',
        'X-Requested-With': 'XMLHttpRequest',
    };
    const token = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]*)/)?.[1];
    if (token) headers['X-XSRF-TOKEN'] = decodeURIComponent(token);
    if (echoIsConfigured()) {
        const socket = echo().socketId();
        if (socket) headers['X-Socket-ID'] = socket;
    }
    if (body !== undefined) headers['Content-Type'] = 'application/json';

    const init: RequestInit = { method, headers, credentials: 'same-origin' };
    if (body !== undefined) init.body = JSON.stringify(body);
    const response = await fetch(url, init);
    if (!response.ok) {
        const answer = (await response.json().catch(() => ({}))) as { errors?: Record<string, string | string[]> };
        const errors = Object.fromEntries(
            Object.entries(answer.errors ?? {}).map(([key, value]) => [key, Array.isArray(value) ? value[0] : value]),
        ) as Record<string, string>;
        throw new RequestError(response.status, errors);
    }
    return (await response.json()) as T;
}
