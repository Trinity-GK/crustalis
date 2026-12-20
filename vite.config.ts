import inertia from '@inertiajs/vite';
import ui from '@nuxt/ui/vite';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import laravel from 'laravel-vite-plugin';
import { google } from 'laravel-vite-plugin/fonts';
import { existsSync, readFileSync } from 'node:fs';
import { defineConfig, lazyPlugins } from 'vite-plus';
import vueDevTools from 'vite-plugin-vue-devtools';
import icons from './resources/js/vite/icons';
import modules from './resources/js/vite/modules';
import uiKit from './resources/js/vite/ui-kit';
import { available, listed } from './scripts/lib/modules.mjs';
import { KITS, currentKit, kitDir } from './scripts/lib/ui.mjs';

const ADMIN_ENTRY = 'modules/admin/resources/js/admin/app.ts';

// Modules in modules/ that aren't installed: their pages name routes that don't exist, so skip them.
const installedModules = listed(process.cwd());
// Icons editors can choose in content: each installed module's content_icons.json (the lists its
// server code accepts), bundled whether or not the code names them.
const contentIcons = installedModules
    .map((name) => `modules/${name}/content_icons.json`)
    .filter((file) => existsSync(file))
    .flatMap((file) => JSON.parse(readFileSync(file, 'utf8')) as string[]);
const removedModules = available(process.cwd())
    .filter((name) => !installedModules.includes(name))
    .map((name) => `modules/${name}/**`);
// Without the admin module there's no admin bundle, so the modules' admin code isn't checked either
// (tsconfig.json leaves it out too, see scripts/modules.mjs).
const adminCode = installedModules.includes('admin') ? [] : ['modules/*/resources/js/admin/**'];
// The site's other UI kits: their packages may not be installed (scripts/lib/ui.mjs).
const siteKit = currentKit(process.cwd());
const otherKits = Object.keys(KITS)
    .filter((kit) => kit !== siteKit)
    .map((kit) => `${kitDir(kit)}/**`);

export default defineConfig({
    lint: {
        ignorePatterns: [
            'public/**',
            'bootstrap/ssr/**',
            'storage/**',
            'target/**',
            'auto-imports.d.ts',
            'components.d.ts',
            'resources/js/shared/generated/**',
            // Typed by the `railway` package, installed only when deploying there.
            'deploy/railway/**',
            ...removedModules,
            ...adminCode,
            ...otherKits,
        ],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: [
            '**/*.md',
            // Inputs for the fuzz targets, kept as they are, broken ones too.
            'fuzz/**',
            'resources/views/**',
            'storage/**',
            'auto-imports.d.ts',
            'components.d.ts',
            'resources/js/shared/generated/**',
        ],
    },
    plugins: lazyPlugins(() => [
        laravel({
            // Two bundles, one per service: the public site and the admin panel never share JS or CSS.
            // The admin's is the admin module's, so a site without it builds only the site's.
            input: ['resources/js/site/app.ts', ...(installedModules.includes('admin') ? [ADMIN_ENTRY] : [])],
            // Server-side rendering is for the public site only (see src/http/middleware/handle_inertia_requests.rs).
            ssr: 'resources/js/site/ssr.ts',
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
            // Fonts are downloaded at build time and served from /build like any asset: no requests
            // to Google at runtime, and the CSP stays 'self'. Admins pick the site's body and heading
            // fonts from these under Settings → Fonts (modules/fonts). Add families with google(),
            // bunny(), fontsource() or local() from 'laravel-vite-plugin/fonts'.
            fonts: [
                google('Inter', { weights: [400, 500, 600, 700], preload: [{ weight: 400 }, { weight: 600 }] }),
                google('Lora', {
                    weights: [400, 600, 700],
                    fallbacks: ['Georgia', 'serif'],
                    preload: [{ weight: 600 }],
                }),
            ],
        }),
        inertia({ ssr: 'resources/js/site/ssr.ts' }),
        vue({
            template: {
                transformAssetUrls: { base: null, includeAbsolute: false },
            },
        }),
        // Nuxt UI powers the admin bundle; the site uses the UI kit in cms.ui.json (shadcn-vue unless changed)...
        ui({
            router: 'inertia',
            colorMode: false,
            // Bundle every icon the code uses so nothing is fetched from the Iconify API at runtime (CSP-safe)...
            // TypeScript too: modules name their sidebar icons in nav.ts, and Rust for the content types
            // they add (`ContentType::new(…, "i-lucide-…", …)`).
            icon: {
                clientBundle: {
                    scan: {
                        globInclude: ['{resources/js,modules}/**/*.{vue,ts}', 'modules/*/src/**/*.rs'],
                        globExclude: ['node_modules', 'dist', 'build', '.*'],
                    },
                },
            },
            ui: {
                colors: { primary: 'indigo', neutral: 'zinc' },
            },
        }),
        tailwindcss(),
        // <Icon name="lucide:house" /> in both bundles: only the icons the code names are bundled, at
        // build time, so nothing is fetched at runtime. Custom SVGs in resources/icons are the `cms`
        // set. Add sets by installing @iconify-json/<set> and listing them here.
        icons({ sets: ['lucide'], scan: ['resources/js', 'modules'], safelist: contentIcons }),
        // Pages and admin sidebar entries from the modules in cms.modules.json (docs/modules.md).
        modules(),
        // The site's UI kit (cms.ui.json): `@/site/components/ui/*` resolves to its components.
        uiKit(),
        // Vue DevTools while developing (like Nuxt DevTools): Alt+Shift+D opens it in the page. The
        // pages come from Rust, not Vite's index.html, so it attaches to each app's entry instead.
        vueDevTools({ appendTo: /resources\/js\/(site|admin)\/app\.ts$/ }),
        // The built SSR bundle carries its dependencies, so its container needs only Node and
        // bootstrap/ssr. Builds only: the dev server must load packages like Vue from node_modules as
        // they are, since inlining a CommonJS entry fails with "module is not defined".
        {
            name: 'ssr-bundle-dependencies',
            config: (_, { command }) => (command === 'build' ? { ssr: { noExternal: true } } : {}),
        },
    ]),
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
