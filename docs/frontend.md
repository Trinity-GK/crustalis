# Frontend

Inertia v3 + Vue 3 + TypeScript, built by Vite (vite-plus). The server picks the page component and sends its props; there is no separate API for pages.

## Two bundles

| | Site (`resources/js/site`) | Admin (the admin module: `modules/admin/resources/js/admin`) |
| --- | --- | --- |
| UI | Tailwind and the [UI kit](features/ui-kits.md) in `cms.ui.json`: shadcn-vue unless changed (`npm run ui:set <kit>`) | Nuxt UI (auto-imported components) |
| Rendering | Server-rendered (`INERTIA_SSR=true`), then hydrated | Browser only |
| Layouts | Per page (`<SiteLayout title description>`), so SEO tags render on the server | Persistent, chosen by page name in `admin/app.ts` |
| Links | `<Link prefetch>` | Prefetch on hover for every link |

They share no JS or CSS. Shared code lives in `resources/js/shared`.

## Coming from Nuxt

| Nuxt | Here |
| --- | --- |
| `pages/`, `nuxi add page` | Rust routes + `npm run make:page -- name` |
| `useFetch` | Handler props; `useHttp` for non-page requests |
| `layouts/`, `definePageMeta` | Persistent layouts; `<PageMeta title>` and `<PageActions>` (header buttons) |
| `pageTransition` | View Transitions cross-fade ([transitions.ts](../resources/js/shared/transitions.ts)) |
| `<ClientOnly>` | [ClientOnly.vue](../resources/js/shared/components/ClientOnly.vue); `<LocalTime>` shows a date or time as a `<time datetime>` element, in the visitor's zone or with `utc` the same everywhere, and `<Placeholders>` puts one inside a translated sentence |
| Typed `$fetch`, typed routes | Types generated from Rust (`types:generate`); `route('accounts.admin.users.edit', { user: 3 })` (`routes:generate`) |
| `useHead` / `useSeoMeta` | `head::merge` in the handler (server), `<SeoHead>` / `<Head>` in Vue |
| `@nuxtjs/color-mode` | System/light/dark before first paint ([theme.ts](../resources/js/shared/theme.ts)) |
| `@nuxt/image` | Responsive media-library images in Markdown |
| `@nuxtjs/i18n` | [Languages](languages.md) |
| Route rules / ISR | The content cache |
| Nuxt DevTools | Vue DevTools (Alt+Shift+D) in dev |

Optional features are modules ([modules.md](modules.md)): each adds its own pages, sidebar entries, overview cards, editor panels and `<head>` tags. Fonts (the `fonts` module) and image services (the `image_providers` module) are modules too.

## Types from Rust

Structs that reach the browser derive `TS` with `#[ts(export)]`. `npm run types:generate` writes them to `resources/js/shared/generated`, re-exported from `shared/types.ts`. Renaming a field in Rust then fails `npm run types:check` wherever Vue still uses the old name. CI fails if the generated files are stale.

## Forms

Every form's rules live once, in its Rust `#[laravel::input]` struct. For live validation (Precognition):

1. Handler takes `Form<T>` instead of `Valid<T>`.
2. Route gets `.middleware(precognitive)`.
3. Vue: `useForm(method, url, data)`, `form.validate('field')` on blur, `form.submit()`.

Only `Form<T>` handlers may get the middleware: a `Valid<T>` handler has no early exit and would save during a live check. Server validation messages are translated (see [Languages](languages.md)).

## Data requests

`useHttp<Request, Response>(method, route(...), data)` for JSON endpoints, with the response type from Rust. Example: the editor's Markdown preview and image picker ([MarkdownEditor.vue](../modules/pages/resources/js/admin/components/MarkdownEditor.vue)), and [Http.vue](../modules/examples/resources/js/admin/pages/admin/examples/Http.vue).

## Toasts and notices

Handlers call `inertia::flash("toast", "Page saved.")`; the admin shows it as a toast. Server strings are translated on the way out.

## Admin conveniences

- **Command palette:** Ctrl+K / ⌘K, or *Search…* at the top of the sidebar ([CommandPalette.vue](../modules/admin/resources/js/admin/components/CommandPalette.vue)). It lists every sidebar screen, a few actions (new page, upload media, add user, view site, light/dark), and what modules search for as you type: the pages module's `commands.ts` finds pages through `pages.admin.page_search.index`. Screens and actions follow the user's permissions, and the server checks the page search too. A module's sidebar entries show up there automatically; its own search and actions come from `resources/js/admin/commands.ts` ([modules.md](modules.md#the-frontend-half)).
- **Unsaved changes:** `useUnsavedChanges(form)` ([unsaved.ts](../modules/admin/resources/js/admin/lib/unsaved.ts)) asks before leaving a form with unsaved edits, by link, back/forward or closing the tab. A successful save resets it. The admin's editing forms use it; add it to new ones.

## Fonts

Fonts are self-hosted, like `@nuxt/fonts`: the families in `vite.config.ts` (`fonts: [google('Inter', …), google('Lora', …)]`, from `laravel-vite-plugin/fonts`; also `bunny()`, `fontsource()` and `local()`) are downloaded during the build and served from `/build` with the other assets. Browsers never contact Google, and the CSP stays `font-src 'self'`. The plugin also generates metric-matched fallback faces, so text doesn't jump when the font arrives.

The **fonts** module (installed by default) uses them: admins choose the body and heading fonts under Admin → Settings → Fonts (or "System font"). Its [fonts.rs](../modules/fonts/src/fonts.rs) reads the plugin's manifest and puts in `<head>` the font CSS (inline, so it doesn't hold up the first paint; its font URLs follow `ASSET_URL`), preloads for only the fonts in use, and `--font-body` / `--font-heading` in a nonce'd `<style>`. The site's `--font-sans` and headings use those variables; the admin uses the body font. Without built fonts, with `FONTS_ENABLED=false` or without the module (`npm run module:remove fonts`), pages use system fonts; remove the families from `vite.config.ts` too, so the build stops downloading them.

To add a family: add it to `fonts` in `vite.config.ts` and rebuild; it appears under Settings → Fonts. Large scripts like Japanese (`google('Noto Sans JP', { subsets: ['japanese'] })`) download many files; Japanese text otherwise falls back to the visitor's system fonts.

## Icons

`<Icon name="lucide:house" />` ([Icon.vue](../resources/js/shared/components/Icon.vue)) works in both bundles, like `@nuxt/icon`. The build scans the code for `set:name` strings and bundles only those SVGs ([icons.ts](../resources/js/vite/icons.ts)), so nothing is fetched at runtime and the site's server-rendered HTML already has them. A name that doesn't exist fails the build.

- **Sets:** `lucide`, plus `cms`, the SVG files in `resources/icons` (`cms:logo`). Add an Iconify set by installing `@iconify-json/<set>` and listing it in `vite.config.ts`.
- **Icons chosen in content:** editors pick from a module's `content_icons.json` with the admin's `<IconPicker>` (the menus module's [list](../modules/menus/content_icons.json), for menu links). The build bundles every installed module's list, and the module's server code refuses any other name, so content can't name an icon the site doesn't have. Add a name there to offer it.
- The admin's Nuxt UI components keep their own `i-lucide-*` icons.

## Builds

| Command | Output |
| --- | --- |
| `npm run build` | `public/build` (both bundles, hashed, cached for a year) |
| `npm run build:ssr` | Also `bootstrap/ssr/ssr.js`, self-contained; serve with `npm run ssr` |

`ASSET_URL` serves `public/build` from a CDN.
