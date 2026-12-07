// Server-side rendering for the public site. The Inertia Vite plugin wraps this call in a small HTTP
// server (`npm run ssr`) that the Rust app asks for each page's first HTML. Only the site is rendered
// this way; the admin panel stays client-side.
import { createInertiaApp } from '@inertiajs/vue3';

void createInertiaApp({
    pages: './pages',
});
