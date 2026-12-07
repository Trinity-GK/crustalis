import '../../css/admin.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import ui from '@nuxt/ui/vue-plugin';
import { prefetchOnHover } from '@/shared/prefetch';

void createInertiaApp({
    progress: {
        color: '#4f46e5',
    },
    withApp: (app) => {
        app.use(ui);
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
