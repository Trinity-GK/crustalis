import '../../css/admin.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import { resolvePage } from '@/shared/modules';
import { pages as modulePages } from 'virtual:cms-modules/admin';
import { withPageTransitions } from '@/shared/transitions';
import ui from '@nuxt/ui/vue-plugin';
import AdminAccountLayout from '@/admin/layouts/AdminAccountLayout.vue';
import AdminAuthLayout from '@/admin/layouts/AdminAuthLayout.vue';
import AdminLayout from '@/admin/layouts/AdminLayout.vue';
import { prefetchOnHover } from '@/shared/prefetch';
import { startRealtime } from '@/shared/realtime';
import { reportError, startErrorReporting } from '@/shared/error-reporting';

startErrorReporting('admin');

// The site's own staff pages (`npm run make:page -- admin/…`) come first, then the modules' (this
// module's own included).
const ownPages = Object.fromEntries(
    Object.entries(import.meta.glob('/resources/js/admin/pages/**/*.vue')).map(([path, load]) => [
        path.replace('/resources/js/admin/', './'),
        load,
    ]),
);

void createInertiaApp({
    resolve: resolvePage(ownPages, modulePages),
    progress: {
        color: '#4f46e5',
    },
    defaults: { visitOptions: withPageTransitions },
    // Live props and Echo (see shared/realtime.ts); off when the server has no WebSocket server.
    live: await startRealtime(),
    // Persistent layouts, like Nuxt's: picked by page name and kept mounted while pages change, so the
    // sidebar, open menus and toasts survive navigation. Pages describe themselves with <PageMeta>.
    layout: (name) => {
        if (name === 'Error') return null;
        if (name.startsWith('auth/')) return { auth: AdminAuthLayout };
        if (name.startsWith('settings/')) return { app: AdminLayout, account: AdminAccountLayout };
        return { app: AdminLayout };
    },
    withApp: (app) => {
        app.use(ui);
        app.config.errorHandler = (error) => {
            reportError(error);
            console.error(error);
        };
    },
});

// Pages load on hover, before the click, like NuxtLink (the site uses <Link prefetch> instead).
if (typeof document !== 'undefined') {
    prefetchOnHover(document.body);
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
