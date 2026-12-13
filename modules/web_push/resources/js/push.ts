// This browser's push subscription, shared by the site's button and the admin's switch. The worker
// (modules/web_push/src/worker.js) is registered on its own scope, /web-push/, so it never
// handles the pages themselves.

export interface BrowserSubscription {
    endpoint: string;
    p256dh: string;
    auth: string;
}

const WORKER = '/web-push/worker.js';

export function supported(): boolean {
    return (
        typeof window !== 'undefined' &&
        'serviceWorker' in navigator &&
        'PushManager' in window &&
        'Notification' in window
    );
}

function keyBytes(key: string): Uint8Array<ArrayBuffer> {
    const base64 = (key + '='.repeat((4 - (key.length % 4)) % 4)).replace(/-/g, '+').replace(/_/g, '/');
    const raw = atob(base64);
    const bytes = new Uint8Array(raw.length);
    for (let index = 0; index < raw.length; index++) bytes[index] = raw.charCodeAt(index);
    return bytes;
}

async function active(registration: ServiceWorkerRegistration): Promise<void> {
    const worker = registration.installing ?? registration.waiting;
    if (registration.active || !worker) return;
    await new Promise<void>((resolve) => {
        worker.addEventListener('statechange', () => {
            if (worker.state === 'activated') resolve();
        });
    });
}

function shape(subscription: PushSubscription): BrowserSubscription {
    const json = subscription.toJSON();
    return { endpoint: subscription.endpoint, p256dh: json.keys?.p256dh ?? '', auth: json.keys?.auth ?? '' };
}

/** Asks for permission if needed, then subscribes with the site's public key. `null` when refused. */
export async function subscribe(key: string): Promise<BrowserSubscription | null> {
    if ((await Notification.requestPermission()) !== 'granted') return null;
    const registration = await navigator.serviceWorker.register(WORKER, { scope: '/web-push/' });
    await active(registration);
    const existing = await registration.pushManager.getSubscription();
    if (existing) {
        // Subscribed under an older key pair: the push service would refuse what's signed now.
        const old = existing.options.applicationServerKey;
        const fresh = keyBytes(key);
        if (old && new Uint8Array(old).every((byte, index) => byte === fresh[index])) return shape(existing);
        await existing.unsubscribe();
    }
    const subscription = await registration.pushManager.subscribe({
        userVisibleOnly: true,
        applicationServerKey: keyBytes(key),
    });
    return shape(subscription);
}

/** This browser's subscription, if it has one. */
export async function current(): Promise<BrowserSubscription | null> {
    if (!supported()) return null;
    const registration = await navigator.serviceWorker.getRegistration('/web-push/');
    const subscription = await registration?.pushManager.getSubscription();
    return subscription ? shape(subscription) : null;
}
