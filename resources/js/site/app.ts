import '../../css/site.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import { withPageTransitions } from '@/shared/transitions';

void createInertiaApp({
    // The site's CSP allows no inline <style>, so the progress bar's CSS ships in site.css instead...
    progress: {
        includeCSS: false,
        showSpinner: false,
    },
    defaults: { visitOptions: withPageTransitions },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
