<script setup lang="ts">
// Cloudflare Turnstile, shown only when the server has keys for it (src/support/turnstile.rs).
// The script loads on demand in the browser, never during SSR. Each token works once, so the parent
// calls reset() after every submit.
import { onBeforeUnmount, onMounted, ref } from 'vue';

interface Turnstile {
    render(element: HTMLElement, options: Record<string, unknown>): string;
    reset(id: string): void;
    remove(id: string): void;
}

declare global {
    interface Window {
        turnstile?: Turnstile;
    }
}

const props = defineProps<{ siteKey: string }>();
const token = defineModel<string>({ default: '' });

const container = ref<HTMLElement>();
let widgetId: string | undefined;

const SCRIPT = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';
let loading: Promise<Turnstile> | undefined;

function load(): Promise<Turnstile> {
    if (window.turnstile) {
        return Promise.resolve(window.turnstile);
    }

    loading ??= new Promise((resolve, reject) => {
        const script = document.createElement('script');
        script.src = SCRIPT;
        script.async = true;
        script.onload = () => (window.turnstile ? resolve(window.turnstile) : reject(new Error('Turnstile missing')));
        script.onerror = () => {
            loading = undefined;
            reject(new Error('Turnstile failed to load'));
        };
        document.head.append(script);
    });

    return loading;
}

onMounted(async () => {
    const turnstile = await load();
    if (!container.value) {
        return;
    }

    widgetId = turnstile.render(container.value, {
        sitekey: props.siteKey,
        theme: 'auto',
        callback: (value: string) => (token.value = value),
        'expired-callback': () => (token.value = ''),
        'error-callback': () => (token.value = ''),
    });
});

onBeforeUnmount(() => {
    if (widgetId) {
        window.turnstile?.remove(widgetId);
    }
});

function reset(): void {
    token.value = '';
    if (widgetId) {
        window.turnstile?.reset(widgetId);
    }
}

defineExpose({ reset });
</script>

<template>
    <div ref="container" class="min-h-[65px]" />
</template>
