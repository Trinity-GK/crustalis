// The browser notifications worker, served at /web-push/worker.js by subscriptions.rs beside it
// (not bundled by Vite). Its scope is /web-push/, so it never handles the site's own requests: it
// only shows each push and opens its link when clicked.

self.addEventListener('install', () => self.skipWaiting());

self.addEventListener('activate', (event) => event.waitUntil(self.clients.claim()));

self.addEventListener('push', (event) => {
    let message = {};
    try {
        message = event.data ? event.data.json() : {};
    } catch {
        return;
    }
    if (!message.title) {
        return;
    }
    event.waitUntil(
        self.registration.showNotification(message.title, {
            body: message.body || '',
            tag: message.tag || undefined,
            data: { url: message.url || null },
        }),
    );
});

self.addEventListener('notificationclick', (event) => {
    event.notification.close();
    const url = event.notification.data && event.notification.data.url;
    if (!url) {
        return;
    }
    event.waitUntil(
        self.clients.matchAll({ type: 'window', includeUncontrolled: true }).then((windows) => {
            const open = windows.find((window) => window.url === url);
            return open ? open.focus() : self.clients.openWindow(url);
        }),
    );
});
