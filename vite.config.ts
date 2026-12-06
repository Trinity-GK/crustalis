import inertia from '@inertiajs/vite';
import ui from '@nuxt/ui/vite';
import tailwindcss from '@tailwindcss/vite';
import vue from '@vitejs/plugin-vue';
import laravel from 'laravel-vite-plugin';
import { defineConfig, lazyPlugins } from 'vite-plus';

export default defineConfig({
    lint: {
        ignorePatterns: [
            'public/**',
            'bootstrap/ssr/**',
            'storage/**',
            'target/**',
            'auto-imports.d.ts',
            'components.d.ts',
        ],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**', 'auto-imports.d.ts', 'components.d.ts'],
    },
    plugins: lazyPlugins(() => [
        laravel({
            // Two bundles, one per service: the public site and the admin panel never share JS or CSS.
            input: ['resources/js/site/app.ts', 'resources/js/admin/app.ts'],
            refresh: ['resources/views/**'],
            // The Rust server uses HTTP by default.
            detectTls: false,
        }),
        inertia(),
        vue({
            template: {
                transformAssetUrls: { base: null, includeAbsolute: false },
            },
        }),
        // Nuxt UI powers the admin bundle only; the site bundle uses shadcn-vue...
        ui({
            router: 'inertia',
            colorMode: false,
            // Bundle every icon the code uses so nothing is fetched from the Iconify API at runtime (CSP-safe)...
            icon: { clientBundle: { scan: true } },
            ui: {
                colors: { primary: 'indigo', neutral: 'zinc' },
            },
        }),
        tailwindcss(),
    ]),
    server: {
        host: 'localhost',
        // The app writes to storage/ and Cargo to target/: neither is a change to the frontend.
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
