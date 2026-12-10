// Server-side rendering for the public site. The Inertia Vite plugin wraps this call in a small HTTP
// server (`npm run ssr`) that the Rust app asks for each page's first HTML. Only the site is rendered
// this way; the admin panel stays client-side.
import { createInertiaApp } from '@inertiajs/vue3';
import { resolvePage } from '@/shared/modules';
import { pages as modulePages } from 'virtual:cms-modules/site';
import setupUi from '@/site/ui-kit';

void createInertiaApp({
    resolve: resolvePage(import.meta.glob('./pages/**/*.vue'), modulePages),
    withApp: (app) => setupUi(app),
});
