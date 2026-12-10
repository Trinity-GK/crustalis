import type { App } from 'vue';
import Icon from '@/shared/components/Icon.vue';
import { h } from 'vue';
import { createVuetify } from 'vuetify';

// Vuetify's theme is off: it would add a <style> tag the site's CSP blocks. kit.css sets its colour
// variables from the site's palette instead. Its icons are the site's own (<Icon>), so no icon font.
export default function setupUi(app: App): void {
    app.use(
        createVuetify({
            ssr: true,
            theme: false,
            icons: {
                defaultSet: 'cms',
                sets: { cms: { component: (props) => h(Icon, { name: String(props.icon) }) } },
                aliases: {
                    checkboxOn: 'lucide:square-check',
                    checkboxOff: 'lucide:square',
                    checkboxIndeterminate: 'lucide:square-minus',
                    close: 'lucide:x',
                    clear: 'lucide:circle-x',
                    cancel: 'lucide:circle-x',
                    success: 'lucide:circle-check',
                    info: 'lucide:info',
                    warning: 'lucide:triangle-alert',
                    error: 'lucide:circle-alert',
                },
            },
        }),
    );
}
