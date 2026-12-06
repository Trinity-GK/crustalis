import '../../css/admin.css';
import { createInertiaApp, router } from '@inertiajs/vue3';
import ui from '@nuxt/ui/vue-plugin';

void createInertiaApp({
    progress: {
        color: '#4f46e5',
    },
    withApp: (app) => {
        app.use(ui);
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
