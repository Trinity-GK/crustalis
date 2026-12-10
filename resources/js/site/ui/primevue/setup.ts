import type { App } from 'vue';
import PrimeVue from 'primevue/config';
// The Aura theme for the components this kit uses, rendered at build time (resources/js/vite/ui-kit.ts)
// so server-rendered pages are styled before any script runs.
import 'virtual:cms-ui.css';

export default function setupUi(app: App): void {
    // `theme: 'none'`: the theme is already in the stylesheet above, so components don't inject it again.
    app.use(PrimeVue, { theme: 'none' });
}
