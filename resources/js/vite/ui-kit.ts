// The site's UI kit (cms.ui.json, scripts/lib/ui.mjs): `@/site/components/ui/<component>` and
// `@/site/ui-kit` resolve to resources/js/site/ui/<kit>/, so pages never name a kit. For PrimeVue,
// `virtual:cms-ui.css` is its Aura theme rendered at build time: the site's CSP allows no injected
// <style>, and a server-rendered page then looks right before any script runs.
import { join, sep } from 'node:path';
import type { Plugin } from 'vite';
import { UI_LIST, currentKit, kitDir } from '../../../scripts/lib/ui.mjs';

const CSS = 'virtual:cms-ui.css';

export default function uiKit(): Plugin {
    const root = process.cwd();
    const kit = currentKit(root);
    const dir = join(root, kitDir(kit)).split(sep).join('/');

    return {
        name: 'cms-ui-kit',
        config: () => ({
            resolve: {
                alias: [
                    { find: /^@\/site\/components\/ui\//, replacement: `${dir}/` },
                    { find: /^@\/site\/ui-kit$/, replacement: `${dir}/setup.ts` },
                    { find: /^@\/site\/ui-kit\.css$/, replacement: `${dir}/kit.css` },
                ],
            },
        }),
        resolveId: (id) => (id === CSS ? `\0${CSS}` : undefined),
        async load(id) {
            if (id !== `\0${CSS}`) return undefined;
            return kit === 'primevue' ? primeVueStyles() : '';
        },
        configureServer(server) {
            server.watcher.add(join(root, UI_LIST));
            server.watcher.on('change', (file) => {
                if (file.endsWith(UI_LIST)) {
                    server.config.logger.info('cms.ui.json changed: restart the dev server to switch UI kits.');
                }
            });
        },
    };
}

interface PrimeStyle {
    getCommonThemeStyleSheet(): string;
    getThemeStyleSheet(): string;
    getStyleSheet(): string;
}

/** The components resources/js/site/ui/primevue uses, by their style module. */
const PRIME_COMPONENTS = ['button', 'card', 'checkbox', 'inputtext', 'message', 'tag', 'avatar', 'divider'];

async function primeVueStyles(): Promise<string> {
    const { Theme } = await import('@primeuix/styled');
    const { definePreset } = await import('@primeuix/themes');
    const { default: Aura } = await import('@primeuix/themes/aura');
    // Typed loosely: PrimeVue 4's declarations leave these style sheet methods out.
    const BaseStyle = (await import('@primevue/core/base/style')).default as unknown as PrimeStyle;

    // Aura in the site's indigo and zinc, dark under `.dark` like the rest of the site.
    const shades = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];
    const palette = (color: string) => Object.fromEntries(shades.map((shade) => [shade, `{${color}.${shade}}`]));
    const surface = { 0: '#ffffff', ...palette('zinc') };
    const preset = definePreset(Aura, {
        semantic: {
            primary: palette('indigo'),
            colorScheme: { light: { surface }, dark: { surface } },
        },
    });
    // In the `primevue` layer, which site.css puts below Tailwind's utilities so classes still win.
    Theme.setTheme({ preset, options: { darkModeSelector: '.dark', cssLayer: { name: 'primevue' } } });

    const sheets = [BaseStyle.getCommonThemeStyleSheet(), BaseStyle.getStyleSheet()];
    for (const name of PRIME_COMPONENTS) {
        const style = (await import(`primevue/${name}/style`)).default as PrimeStyle;
        sheets.push(style.getThemeStyleSheet(), style.getStyleSheet());
    }
    return sheets.map((sheet) => sheet.replace(/<style[^>]*>/g, '').replace(/<\/style>/g, '\n')).join('\n');
}
