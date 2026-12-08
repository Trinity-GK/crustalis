// The site's service worker, served at /sw.js by web_app.rs beside it (not bundled by Vite).
// Pages always come from the network and are never stored; when the network is gone, the stored
// offline page is shown instead. Hashed build files are kept, so the offline page and repeat
// visits need no downloads. Change VERSION to drop everything stored by an older worker.

const VERSION = 'v1';
const PAGES = `cms-pages-${VERSION}`;
const ASSETS = `cms-assets-${VERSION}`;
const OFFLINE = '/offline';
const MAX_ASSETS = 150;

self.addEventListener('install', (event) => {
    event.waitUntil(
        caches
            .open(PAGES)
            .then((cache) => cache.add(new Request(OFFLINE, { cache: 'reload' })))
            .then(() => self.skipWaiting()),
    );
});

self.addEventListener('activate', (event) => {
    event.waitUntil(
        caches
            .keys()
            .then((keys) =>
                Promise.all(keys.filter((key) => key !== PAGES && key !== ASSETS).map((key) => caches.delete(key))),
            )
            .then(() => self.clients.claim()),
    );
});

self.addEventListener('fetch', (event) => {
    const request = event.request;
    if (request.method !== 'GET') {
        return;
    }

    if (request.mode === 'navigate') {
        event.respondWith(fetch(request).catch(() => caches.match(OFFLINE, { cacheName: PAGES })));
        return;
    }

    const url = new URL(request.url);
    if (url.origin === self.location.origin && url.pathname.startsWith('/build/assets/')) {
        event.respondWith(fromAssets(request));
    }
});

async function fromAssets(request) {
    const cache = await caches.open(ASSETS);
    const stored = await cache.match(request);
    if (stored) {
        return stored;
    }

    const response = await fetch(request);
    if (response.ok) {
        await cache.put(request, response.clone());
        const keys = await cache.keys();
        await Promise.all(keys.slice(0, Math.max(0, keys.length - MAX_ASSETS)).map((key) => cache.delete(key)));
    }

    return response;
}
