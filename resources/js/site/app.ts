import '../../css/site.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import { startRealtime } from '@/shared/realtime';
import { withPageTransitions } from '@/shared/transitions';

void createInertiaApp({
    // The site's CSP allows no inline <style>, so the progress bar's CSS ships in site.css instead...
    progress: {
        includeCSS: false,
        showSpinner: false,
    },
    defaults: { visitOptions: withPageTransitions },
    // Live props and Echo (see shared/realtime.ts). Nothing connects until a page uses them.
    live: startRealtime(),
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
