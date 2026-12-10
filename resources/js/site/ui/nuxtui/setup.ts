import type { App } from 'vue';
import ui from '@nuxt/ui/vue-plugin';

// Nuxt UI's plugin: icons, head and router support for its components (the admin installs the same).
export default function setupUi(app: App): void {
    app.use(ui);
}
