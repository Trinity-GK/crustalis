import '../../css/site.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import { resolvePage } from '@/shared/modules';
import { pages as modulePages } from 'virtual:cms-modules/site';
import { startRealtime } from '@/shared/realtime';
import { reportError, startErrorReporting } from '@/shared/error-reporting';
import { withPageTransitions } from '@/shared/transitions';

startErrorReporting('site');

void createInertiaApp({
    resolve: resolvePage(import.meta.glob('./pages/**/*.vue'), modulePages),
    // The site's CSP allows no inline <style>, so the progress bar's CSS ships in site.css instead...
    progress: {
        includeCSS: false,
        showSpinner: false,
    },
    defaults: { visitOptions: withPageTransitions },
    // Live props and Echo (see shared/realtime.ts). Nothing connects until a page uses them.
    live: startRealtime(),
    withApp: (app) => {
        app.config.errorHandler = (error) => {
            reportError(error);
            console.error(error);
        };
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}

// Lets the site be installed and show an offline page (src/http/handlers/sw.js). Production only,
// so the dev server's hot reloading never meets a stale worker.
if (import.meta.env.PROD && typeof navigator !== 'undefined' && 'serviceWorker' in navigator) {
    window.addEventListener('load', () => {
        void navigator.serviceWorker.register('/sw.js');
    });
}
