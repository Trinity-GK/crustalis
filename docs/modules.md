# Modules

A module is an optional feature kept apart from the core. What a module may rely on, and what stays stable through 1.x, is in [module-api.md](module-api.md), with a step-by-step guide to writing one: its Rust code, Vue pages, admin sidebar entries, translations and tests live together in `modules/<name>/`, and one line in `cms.modules.json` switches it on. The examples are the first module. The plan for more (SEO and others as modules; menus, search, consent, fonts and image providers moved in 1.4) is in the [roadmap](roadmap.md#14-provisional-features-become-modules).

```shell
npm run module:list              # what's in modules/, and what's installed
npm run module:remove examples   # switch it off
npm run module:add examples      # and back on
npm run module:preset            # the presets; module:preset blog switches to one
npm run module:set forms,mcp     # exactly these (and what they require), nothing else
npm run module:add github:acme/cms-reviews   # a module from another repository (see below)
```

Adding or removing a module edits `cms.modules.json`, the site's dependencies and the workspace's `default-members` in `Cargo.toml` (so only installed modules are built and tested), the type-checked folders in `tsconfig.json`, adds or removes its settings in `.env.example`, and regenerates the TypeScript types and routes. Restart `npm run dev` afterwards. The folder stays in `modules/` when removed, so it can be added again. A module's database tables stay too, since migrations only go forward; `module:remove` lists them.

A module can need another (`requires` in its manifest) or rule one out (`conflicts`). `module:add` adds what it requires first, `module:remove` refuses while an installed module requires it, and both refuse a conflict. Both builds check the same rules, so a hand-edited `cms.modules.json` can't get past them.

**Presets** are starting points, listed in [scripts/lib/presets.mjs](../scripts/lib/presets.mjs): `minimal` (the kernel with no modules), `blog`, `site` and `everything`. A new site picks one with `npm run setup`, which then lists every module with the preset's ticked: arrow keys move, space ticks or unticks, `a` ticks all, Enter confirms. For scripts: `npm run setup -- --preset blog --with forms`, or `--modules forms,mcp` for an exact list. `--yes` asks nothing. Setup also checks the tools it needs first, makes `.env` with a fresh `APP_KEY` if there is none, builds and runs the migrations; `npm run module:preset <name>` switches an existing site to one. CI sets up, builds and tests `minimal`, `blog` and `site`; `everything` is the committed list.

Start a new module with `npm run make:module -- <name>` (`--site` or `--admin` for one half, `--description="…"`): it writes a working module with an on/off setting, pages, a sidebar entry, translations and tests, then installs it. The `cms-generators` skill has the details.

Both builds read `cms.modules.json`. `build.rs` compiles the listed modules into the Rust app, and the Vite plugin in [resources/js/vite/modules.ts](../resources/js/vite/modules.ts) adds their pages to the bundles. A module that's listed but missing, listed twice, or made for another CMS version fails both builds with a message saying which.

## Modules from other repositories

A module can live in its own repository, with its folder at the repository's root (`module.json`, `Cargo.toml`, `src/` and the rest, as below).

```shell
npm run module:add github:acme/cms-reviews          # the default branch
npm run module:add github:acme/cms-reviews#v1.2.0   # a tag or branch; any git URL works too
npm run module:update reviews                       # fetch the same tag or branch again
npm run module:update reviews v1.3.0                # move to another tag
npm run module:search gallery                       # modules listed in modules.registry.json
```

`module:add` clones the repository into `modules/<name>/` and installs it like any other module, so it builds with the site, goes into its Docker image, and is committed with the site's code. `modules/<name>/.source.json` records the address and commit it came from. `module:update` replaces the folder with a fresh copy and refuses while the folder has uncommitted changes; check `git diff` before committing. A module runs with the site's full access to its data, so read one from someone else before you deploy it. Private repositories work with your own git sign-in.

[modules.registry.json](../modules.registry.json) lists modules from other repositories by name, description and source, so `module:add <name>` finds them. To list yours, open a pull request adding it. Each entry needs a `name` (the one in its `module.json`), a one-sentence `description` a `source` (`github:owner/repo#tag`) and the `commit` that tag points at, in full (`git ls-remote <repo> refs/tags/<tag>`). `module:add` refuses a clone that isn't that commit, so a tag moved after review isn't installed. Before each release, CI installs every listed module into a fresh checkout and runs its clippy, its tests and the frontend checks (`npm run ci -- registry`), so a listed module is known to work with the newest CMS.

## The modules in this repository

Each has a reference page in [docs/modules/](modules/), generated from its manifest and code by `npm run modules:docs` (which `module:add` and `module:remove` run too): its settings, permissions, hooks, tables and where it shows up. CI fails when they're out of date.

<!-- modules:begin (generated by npm run modules:docs) -->
| Module | What it adds | Guide |
| --- | --- | --- |
| [`accessibility`](modules/accessibility.md) | Checks every live page as the site renders it (alt text, links and buttons without words, heading levels, form labels, the page language) and the theme's colour contrast, under Admin → Accessibility. | [Accessibility](features/accessibility.md) |
| [`accounts`](modules/accounts.md) | People's accounts: signing up, resetting a forgotten password, the profile, password, sessions and data pages, the user and role screens, resetting someone's two-factor, their roles on each site, and staff viewing the site as a customer. | [Users and security](users-and-security.md) |
| [`admin`](modules/admin.md) | The admin panel: the overview, site settings, email delivery, sites, the audit log, the system and modules screens, and the routes every module's admin screens sit under. Without it the admin service doesn't start. | [Site settings](features/site-settings.md) |
| [`ai`](modules/ai.md) | A writing assistant in the page editor: search descriptions, headlines, summaries and plainer text, from Anthropic, OpenAI or a local model. | [AI writing assistant](features/ai.md) |
| [`analytics`](modules/analytics.md) | Page views counted without cookies or personal data, with countries, campaigns, goals and Core Web Vitals, on a "Site visits" card on the overview. | [Analytics](features/analytics.md) |
| [`api`](modules/api.md) | A headless API: personal access tokens, apps staff register, integrations with service accounts, token-authenticated endpoints and their OpenAPI reference. | [API](features/api.md) |
| [`assistant`](modules/assistant.md) | An assistant on every admin page: staff ask in their own words, and it does the work through the same tools as the MCP server, on Anthropic, OpenAI or a local model. | [Assistant](features/assistant.md) |
| [`bookings`](modules/bookings.md) | Appointments in free slots: bookable services with opening hours, bookings by visitors with emails and calendar files, and a week view for staff. | [Bookings](features/bookings.md) |
| [`calendar`](modules/calendar.md) | A content calendar: scheduled and published items by day, rescheduled by dragging. | [Calendar](features/calendar.md) |
| [`clicks`](modules/clicks.md) | Each page a visitor opens and each click, kept without cookies or personal data, as every visitor's path through the site that day under Admin → Clicks. | [Click paths](features/clicks.md) |
| [`co_editing`](modules/co_editing.md) | Several people edit a page at once: their typing merges live, with each other's cursors and block forms shown, and unsaved work is kept for 14 days. Replaces the page's lock while live updates work. | [Co-editing](features/co-editing.md) |
| [`comments`](modules/comments.md) | Comments under posts and pages: guests or signed-in people, replies, a moderation queue and live updates. | [Comments](features/comments.md) |
| [`consent`](modules/consent.md) | Third-party scripts (analytics, marketing) behind a consent banner, listed under Admin → Settings → Scripts. | [Third-party scripts](features/third-party-scripts.md) |
| [`contact`](modules/contact.md) | A contact form at /contact, its messages in the admin, and an email for each. | [Contact form](features/contact.md) |
| [`content_checks`](modules/content_checks.md) | The editor's built-in checks in the Checks panel: missing alt text, skipped headings, empty or vague links, search titles and descriptions that don't fit, walls of text, and a missing share image. | [Content checks](content.md#checks-before-publishing) |
| [`csp_reports`](modules/csp_reports.md) | Content-Security-Policy violation reports: an endpoint browsers report to, and Admin → CSP reports. | [CSP reports](features/csp-reports.md) |
| [`email`](modules/email.md) | Email templates written in MJML, with versions, a preview and the site's email style; the path every email is sent through, with the suppression list, bounce handling and the sending log. | [Email templates](features/email.md) |
| [`events`](modules/events.md) | Events with dates, repeats and time zones: a list and calendar grid, iCalendar feeds, add-to-calendar links, sign-ups with a waiting list and reminders. | [Events](features/events.md) |
| [`examples`](modules/examples.md) | One small, working demo per feature: the public /examples page and staff-only demos under Admin → Examples. | [Examples](features/examples.md) |
| [`exports`](modules/exports.md) | Any admin list as a CSV or Excel download, following the list's own filters and permission. |  |
| [`feature_flags`](modules/feature_flags.md) | Feature flags and A/B tests: switch features per role, share of visitors or site, and test versions of a block. |  |
| [`feedback`](modules/feedback.md) | "Was this helpful?" under pages of chosen types, and a poll block whose results update live; one answer per visitor a day or per account, without a cookie, under Admin → Feedback. | [Feedback and polls](features/feedback.md) |
| [`feeds`](modules/feeds.md) | Atom feeds of the newest pages, for the whole site and for each tag. | [Feeds](features/feeds.md) |
| [`fonts`](modules/fonts.md) | Self-hosted web fonts: the families in vite.config.ts are downloaded at build time, and staff choose the body and heading fonts under Admin → Settings → Fonts. | [Frontend: fonts](frontend.md#fonts) |
| [`forms`](modules/forms.md) | A form builder: forms editors make in the admin and put on pages with a block. | [Forms](features/forms.md) |
| [`image_providers`](modules/image_providers.md) | Image services that resize media-library images instead of this server: imgproxy, Cloudflare, imgix and Bunny Optimizer, chosen with IMAGE_PROVIDER. | [Responsive images](features/responsive-images.md) |
| [`import`](modules/import.md) | Imports pages, posts and media from a WordPress export or Markdown files. | [Import](features/import.md) |
| [`insights`](modules/insights.md) | How the site is running: slow requests and queries, the queue, scheduled tasks, errors and the log, plus Prometheus metrics. | [Insights](features/insights.md) |
| [`link_checker`](modules/link_checker.md) | Finds broken links in published pages, daily or on demand, under Admin → Broken links. | [Broken links](features/link-checker.md) |
| [`magic_links`](modules/magic_links.md) | Signing in with a one-time link by email, offered on the site's and the admin's login pages. | [Magic links](features/magic-links.md) |
| [`maps`](modules/maps.md) | Places on a map: a location field picked on a map, map blocks and lists of places, with tiles that need no key or can be self-hosted, and address search from the server. | [Maps](features/maps.md) |
| [`mcp`](modules/mcp.md) | Lets AI assistants (MCP clients) work with the CMS as you: an MCP server with OAuth sign-in and personal tokens. | [AI assistants (MCP)](features/mcp.md) |
| [`media`](modules/media.md) | The media library: uploads and folders, image sizes, framing and placeholders, and the /img addresses that serve resized copies. | [Media library](features/media-library.md) |
| [`menus`](modules/menus.md) | The site's main and footer menus, with a label per language and submenus, edited under Admin → Menus. | [Menus](features/menus.md) |
| [`newsletter`](modules/newsletter.md) | A newsletter: double opt-in sign-up, tagged subscribers, and campaigns on email templates, sent to an audience in batches, now or later, with counts and optional tracking. | [Newsletter](features/newsletter.md) |
| [`notifications`](modules/notifications.md) | Notifications for staff and members: in the admin under a live bell, by email, and each person's choice per kind. | [Notifications](notifications.md) |
| [`oauth`](modules/oauth.md) | Apps sign people in with OAuth 2.1: the authorization server AI assistants (MCP) and the API's apps sign in with, and any module's server can use: the consent screen, PKCE, refresh tokens and revocation. | [Apps and sign-in (OAuth)](features/oauth.md) |
| [`og_images`](modules/og_images.md) | Link-preview images (og:image): a 1200×630 card for the site and every live page, drawn on the server. | [SEO](features/seo.md) |
| [`pages`](modules/pages.md) | Pages, posts, content types and entries, tags, globals and the content model: the site's pages, the admin's editors with revisions, translations, approvals and the trash. | [Content](content.md) |
| [`passkeys`](modules/passkeys.md) | Signing in with a passkey (WebAuthn) on the site's and the admin's login pages, managed under account settings. A passkey counts as the second factor for staff. | [Passkeys](features/passkeys.md) |
| [`pdf`](modules/pdf.md) | PDFs made in Rust with Typst, with no browser to install: printable pages of chosen types, linked under them and kept until they change, and documents from templates for other modules. Templates are Typst, kept as versions and previewed in the admin. | [PDF](features/pdf.md) |
| [`plugins`](modules/plugins.md) | Plugins admins install from Admin → System → Plugins without rebuilding: settings, permissions, page blocks, sidebar links, translations and allowed origins, and sandboxed WebAssembly code (blocks, checks, routes, screens, events, email), from a signed package. | [Plugins](features/plugins.md) |
| [`previews`](modules/previews.md) | Shareable links to a page's draft, lasting 1, 7 or 30 days. | [Preview links](features/previews.md) |
| [`profiles`](modules/profiles.md) | Public member pages, opt-in: a handle, avatar, bio and links at /people/{handle}, with what other modules add, and Admin → Profiles to hide one. | [Profiles](features/profiles.md) |
| [`qr_codes`](modules/qr_codes.md) | QR codes for pages and links: short addresses (/q/…) that keep working when a page is renamed, each counted as its own campaign in analytics, made and downloaded as SVG or PNG from the page editor, and a qr block for any link. | [QR codes](features/qr-codes.md) |
| [`rate_limits`](modules/rate_limits.md) | Limits staff set on how often each visitor may ask for an address on the site, on top of the ones built in. | [Rate limits](features/rate-limits.md) |
| [`redirects`](modules/redirects.md) | Redirects staff add by hand, and a log of the 404s they can turn into redirects. | [Redirects and the 404 log](features/redirects.md) |
| [`reports`](modules/reports.md) | One queue for everything members flag: a report button on what modules let members report, Admin → Reports to resolve them with the subject's own actions, and a notice to each reporter. | [Reports](features/reports.md) |
| [`response_cache`](modules/response_cache.md) | Serves visitors' pages from a cache until the data they show changes. | [Response cache](features/response-cache.md) |
| [`routes`](modules/routes.md) | Addresses: languages in addresses (/en/, /jp/), the rules for slugs made from titles, and tidying mistyped addresses. | [Addresses](features/addresses.md) |
| [`search`](modules/search.md) | Site search at /search (the magnifier in the header) over live pages and posts, in the visitor's language. | [Search](features/search.md) |
| [`seo`](modules/seo.md) | What search engines read besides the pages: /robots.txt, and structured data (JSON-LD) on the home page and live pages. The sitemap module serves /sitemap.xml. | [Search engines](features/seo.md) |
| [`sitemap`](modules/sitemap.md) | The sitemap: every public page the site and its modules serve, and staff choose which ones search engines are pointed to. | [Sitemap](features/sitemap.md) |
| [`sms`](modules/sms.md) | Text messages: an SMS channel for notices to staff with a checked phone number, Twilio and Vonage beside the framework's Telnyx, texts for other modules such as booking reminders, and a monthly limit per site. | [Text messages](features/sms.md) |
| [`social_login`](modules/social_login.md) | Signing in and signing up with Google, GitHub or Microsoft, offered on the site's and the admin's login pages. | [Social sign-in](features/social-sign-in.md) |
| [`submissions`](modules/submissions.md) | Members post entries of content types staff open to them, such as guest posts, events or listings: drafts, review before they go live, limits, their own pictures, and Admin → Submissions to approve or send back. | [Submissions](features/submissions.md) |
| [`web_app`](modules/web_app.md) | Makes the site an installable web app with an offline page. | [Installable web app](features/web-app.md) |
| [`web_push`](modules/web_push.md) | Browser notifications: staff get their notices in the browser, and visitors can ask for new posts, all of them or by tag. | [Browser notifications](features/web-push.md) |
| [`webhooks`](modules/webhooks.md) | Posts page and entry changes as signed JSON to the addresses staff add. | [Webhooks](features/webhooks.md) |
<!-- modules:end -->

## What's in a module

```
modules/examples/
├── module.json                 # manifest (below)
├── Cargo.toml                  # the crate `cms-module-examples`
├── src/lib.rs                  # Rust: `pub static MODULE`, plus any submodules
├── resources/js/site/pages/    # site pages (Inertia components), optional
├── resources/js/admin/pages/   # admin pages, optional
├── resources/js/admin/nav.ts   # admin sidebar entries, optional
├── resources/js/admin/commands.ts      # command palette search and actions, optional
├── resources/js/admin/DashboardCard.vue  # a card on the overview, optional
├── resources/js/admin/EditorPanel.vue    # a panel in the page and entry editors, optional
├── resources/js/admin/EditingSession.vue # shared editing of a page (see editing_session), optional
├── resources/css/site.css      # styles for the site bundle (its blocks), optional; admin.css for the admin
├── lang/<locale>/              # site.json, admin.json, server.json, optional
├── database/migrations/        # migrations, optional
└── tests/mod.rs                # feature tests, optional
```

`module.json`:

```json
{
    "name": "examples",
    "description": "One small, working demo per feature…",
    "version": "1.0.0",
    "cms": ">=1.0.0, <2.0.0",
    "bundles": ["site", "admin"],
    "env": {
        "EXAMPLES_ENABLED": { "default": "true", "description": "Serve the example pages…" }
    },
    "tables": []
}
```

| Field | Meaning |
| --- | --- |
| `name` | The folder name: lowercase letters, digits and `_`. Also the module's Rust module name and its key in shared props. |
| `description` | One sentence on what it adds, shown by `npm run module:list` and on Admin → Modules. Required. |
| `version` | The module's own version. |
| `cms` | The CMS versions it works with, as comparisons joined by commas (`>=1.0.0, <2.0.0`). Checked against `version` in `Cargo.toml` by both builds. |
| `bundles` | Which bundles it adds to (`site`, `admin`), for readers; the files decide. |
| `env` | Settings written to `.env.example` by `module:add`, with their local default. |
| `tables` | Database tables it creates, named by `module:remove`. |
| `requires` | Modules it needs installed too. Migrations run in name order, so name its migrations after theirs (the generator dates them today, so that holds). Optional. |
| `conflicts` | Modules it can't be installed next to. Optional. |
| `guide` | Its guide in `docs/`, as `{ "title": "Forms", "path": "features/forms.md" }`, linked from its reference page and the table above. Optional. |

## The Rust half

A module is a crate, `cms-module-<name>`, that depends on the kernel crate `cms-kernel` (whose code is still in the repository's `src/`). It uses the kernel's models, middleware and helpers as `cms_kernel::…` and its own code as `crate::…`, and exports `pub static MODULE`, a value implementing [`Module`](../src/modules/mod.rs):

```rust
use cms_kernel::models::Permission;
use cms_kernel::modules::{Module, Setting};

use crate::models::Review;
```

The site crate (`app/`) lists the installed modules as dependencies in `Cargo.toml` (`module:add` and `module:remove` keep them in step with `cms.modules.json`); its build.rs hands their `MODULE`s to the kernel when the application starts, and re-exports each as `app::modules::<name>` for tests. The framework discovers a module crate's config sections, commands, schedules, events and services like the kernel's own.

| Method | What the core does with it |
| --- | --- |
| `name()` | The module's name. |
| `configure(config)` | Adds to each application's configuration as it's built, on or off: state the module keeps per application, with `config.set(…)`, read back with `laravel::config().get::<T>()`. Tests build many applications in one process, so per-application state belongs here rather than in a `static`. The plugins module keeps its copy of the installed plugins this way. |
| `booted()` | A future run once the application has booted, while the module is on: load what the module keeps in memory, or start a task that keeps it current. Its tables may not exist before `migrate`, so log errors rather than return them. |
| `enabled(config)` | Whether it's switched on in this configuration. Off adds no routes or channels. Default: on. |
| `extend(extensions)` | Registers the module's hooks once, when the modules are installed: `extensions.add::<dyn AccountHooks>(self)` and the kernel's other [extension traits](#the-kernels-extension-traits), `extensions.add::<dyn PageHooks>(self)` for what it adds to pages, `extensions.add::<dyn MediaHooks>(self)` for the media library (below). |
| `routes(route, role)` | Web routes, added after the core's. Add site routes only when `role.serves_site()` and admin routes only when `role.serves_admin()`, behind the same middleware as the core's admin pages. A site with [its own admin](custom-admin.md) has `serves_admin()` false, so your screens are left out and the rest of the module still works. |
| `channels(channels)` | Who may listen to its private and presence broadcast channels. |
| `props(bundle)` | Shared props for every page of the bundle, under `modules.<name>`. Never top-level, so a module can't shadow a core prop. |
| `csp_now(bundle)` | Like `csp`, but a future, for origins read from the database for each request (the consent module's active scripts). Only `https://` origins are kept. |
| `shared_props(bundle, locale)` | Like `props`, but a future, for props that read the database or depend on the visitor's language; merged into `modules.<name>`. Asked only while the module is on, on every page, so cache what it reads. The menus module's site menus are one. |
| `props_for(bundle, user)` | Like `shared_props`, for the signed-in person, such as what they may open; merged into `modules.<name>`. Asked only while someone is signed in and the module is on. The pages module's admin sidebar list of content types is one. |
| `web_middleware()` | Middleware for every web request, as a `MiddlewareGroup`, run right after the site is resolved, so it wraps the account check, imported redirects, the locale, Inertia and the handler (and sees their response). Added whether the module is on or not, so the middleware checks for itself. |
| `page_middleware()` | Middleware around each page as it's sent: after the account check and the locale, around Inertia's rendering, so it sees the finished HTML or JSON (and can answer without running it). Added whether the module is on or not. The response_cache module serves cached pages here. |
| `cacheable_routes()` | Patterns of its public routes (`/blog/{*path}`) whose pages change only when stored data does, which the [response cache](features/response-cache.md) offers staff to cache. Asked while the module is on. |
| `traffic_tables()` | Tables it writes while serving visitors that no page shows (counts, logs), which the response cache doesn't take as a change. Asked of every installed module. Leave out any table whose rows a page shows, or cached pages stay stale. |
| `page_variant()` | What sets this visitor's pages apart from another guest's, as a short string, or `None`; the response cache keeps a copy per value. Asked while the module is on, for each cacheable visit, so keep it cheap. The feature_flags module's flags and experiment groups are one. |
| `public_pages()` | The pages it serves to visitors on the current site, as `PublicPage::new(path, title, group)` (with `.key(…)` for a name that outlives a new address, `.updated_at(…)`, `.languages(…)`). Leave out pages that need signing in, pages their authors keep from search engines, and addresses that only answer forms or scripts. Modules only describe their pages; others gather them, such as the [sitemap](features/sitemap.md) module, which lists them in `/sitemap.xml` for staff to choose from. Asked while the module is on. The contact module's `/contact`, the bookings module's services and the pages module's live pages, lists and tags are examples. |
| `reportable()` | What members may report of the module's content, as a `&'static dyn Reportable`: its kinds, each thing's title, text, link and author on the current site (`None` when it's gone or the reporter can't see it), and the actions staff may take, which the module carries out itself. The [reports](features/reports.md#for-developers) module takes the reports and shows them to staff; the module needs nothing from it. The comments module is the example. Asked while the module is on. |
| `profile_section(user)` | What the module adds to `user`'s public profile, as a `ProfileSection`: a translated title and up to ten items, each a title, a path on the site, an optional plain-text excerpt and a date. Return only what visitors could see anyway, or `None`. The [profiles](features/profiles.md#for-developers) module shows them; the module needs nothing from it. The comments module adds the member's latest comments. Asked while the module is on. |
| `exports()` | Lists staff can download as Excel or CSV through the exports module, each with the list's permission and a function that builds its rows from the request's filters ([Exports](features/exports.md#for-module-authors)). |
| `plain_cookies()` | Cookies the module's own script on the site sets and its server code reads: left unencrypted, since the browser writes them, so check their values like any input. The consent module's `cms_consent` is one; the feature_flags module reads it. |
| `report(error)` | Called for each failure the app reports (server errors, failed jobs and tasks) after it's logged; return at once and spawn any work. Asked of every installed module, on or not. The insights module counts errors this way. |
| `share_image()` | The site's share image (`og:image`) the module draws, for pages with none of their own: the site's other pages, and live pages no module draws one for. The first switched-on module that answers wins. The og_images module's site card is the example. |
| `site_overview(user)` | An object whose keys join the AI assistants' `site_overview` (the pages module's `content_types`). It can't replace the core's keys (`site`, `languages`, `modules`, `you`). Check permissions here. |
| `permission_text(key)` | How the roles editor shows one of the module's `permissions_now` when a plain translation of its label isn't enough: the label in the current language and the heading it goes under. The pages module names each content type's permissions this way, under "Content types". |
| `csp_reports()` | The path browsers should report policy violations to. The core adds it to the policy (`report-uri`, and `report-to` through `Reporting-Endpoints`) on both services; with no module naming one, the policy asks for no reports. |
| `api_routes(route, role)` | Routes under `/api`, like `routes` for the web. The api module's token-authenticated endpoints are here. |
| `head(bundle)` | Fixed tags for the `<head>` of every page of `site` or `admin`, such as the web_app module's manifest link. Never built from input; only added while the module is on. |
| `csp(bundle)` | Origins its pages need in the content security policy (`img`, `connect`, `font`, `frame`). Only `https://host`, `https://host:port` and `https://*.domain.tld` are accepted, and only while the module is on; the core drops anything else (a bare `*` included) and logs a warning. |
| `permissions()` | Permissions it adds to the roles editor, as `(Permission::Module("<module>.<what>"), "Label")`. Shown under the module's name in Admin → Roles; admins hold them all. Keys not named for the module are dropped with a warning. |
| `permission_prefixes()` | Other names its permission keys may start with, for keys it took over from the core and kept so roles keep their grants: the pages module's `posts`, `content_model` and `globals`. A prefix that's another installed module's name is ignored. |
| `settings()` | Settings staff with `settings.manage` edit under Admin → Settings → the module. Read them with `cms_kernel::modules::settings::of("<module>".to_owned())`, which takes a `String`. |
| `permissions_now()` | Permissions known only while running, such as those of the plugins switched on for the current site, with their labels. A key the core or a module already uses is left out. |
| `translations_now(locale, bundle)`, `translate_now(locale, text)` | Interface strings known only while running: all of them for a bundle's frontend, or one for the server's messages. The files' translations win. |
| `tools()` | Tools an AI assistant may call through the mcp module, as the person who connected it. Names start with the module's name; they're offered only while the module is on. See [AI tools](module-api.md#ai-tools). |
| `notices()` | The kinds of notice the module sends with `notices::send` (keys like `comments.new`), listed in each person's notification settings. See [Notifications](notifications.md). |
| `notice_choice(user, kind, channel)` | A person's own choice of whether to get notices of `kind` by `channel`, from the module that stores choices (notifications); `None` leaves the kind's default. Asked only while the module is on. |
| `site_scoped()` | Route parameters naming rows of the module's per-site tables (`Scoped::Site(param, table)` or `Scoped::Page(param, table)`). A request naming another site's row gets `404` before any handler runs. The kernel has no per-site tables of its own in this list: pages, menus and consent name theirs here. |
| `checks(config)` | Problems in the module's configuration, as `Check::warning` or `Check::error`: logged at startup, listed by `laravel doctor` (an error fails it) and on Admin → System. Only asked while the module is on. See [Checks](#checks). |

### The kernel's extension traits

Hooks that only one part of the site asks for are in traits of their own, so a module implements the groups it takes part in and nothing else. They're in `cms_kernel::modules`, need no other module, and are registered in `extend` like the page hooks below:

```rust
use cms_kernel::models::User;
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture, Task};

impl Module for Reviews {
    // name(), routes() and the rest …

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
    }
}

impl AccountHooks for Reviews {
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> { … }
    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> { … }
}
```

Every method has a default that does nothing. Until 3.0, the same methods are also on `Module`, deprecated since 2.6: a module that doesn't register a trait is still asked through its `Module` methods, so modules written before 2.6 work unchanged. Once a module registers a trait, only the trait is asked, so move all of that trait's methods at once. To move a module over, cut the methods out of `impl Module` into an `impl <Trait>` with the same signatures, and add one `extensions.add::<dyn <Trait>>(self)` line per trait to `extend`. A test that calls one directly names the trait, as in `AccountHooks::forget(&MODULE, &user)`, since `MODULE.forget(…)` would reach the deprecated `Module` default.

**`AccountHooks`**: what the module keeps about people and offers them about their account.

| Method | What the core does with it |
| --- | --- |
| `personal_data(user)` | What the module keeps about a person (by id, or by email through `user.verified_email()`, never the unconfirmed address), added to their data export under the module's name; `None` when nothing. Leave out secrets. Asked of every installed module, on or off. |
| `forget(user)` | Deletes what the module keeps about a person when their account is deleted, by them or by an admin, in the same transaction as the account (an error leaves everything as it was). Asked of every installed module, on or off. A module that stores anything about people should implement both. |
| `reclaim(user)` | Removes the ways to sign in the module keeps for a person (linked accounts, say) when the owner of an address takes back an account someone else made with it and never confirmed. Asked of every installed module, on or off. |
| `key_sign_in(user)` | Whether the person has a way in that proves two factors on its own, such as a passkey; staff with one don't owe an authenticator app in a session that signed in with it. Asked of switched-on modules. The passkeys module is the example. |
| `account_choices(user)`, `set_account_choice(user, key, on)` | What the module offers people about their account, such as a newsletter (`AccountChoice`: a key, an English label and whether it's on). The sign-up form shows each as an unticked box (`user` is `None` there), and **Settings → Profile** as a switch; the kernel calls `set_account_choice` with the answer. A choice that fails at sign-up doesn't stop the account. The newsletter's `members.rs` is the example. |

**`MailHooks`**: email the module sends for the rest of the site. The email module and the newsletter implement it.

| Method | What the core does with it |
| --- | --- |
| `restyle_mail(mail)` | Its own version of one of the kernel's account emails (`CoreMail`: the key, such as `core.reset-password`, the site, the language and the translated wording), as a subject, HTML and plain text, or `None` to leave it. The kernel's `cms` mailer asks the switched-on modules before it sends one; the first answer wins, and an error sends the built-in email. The email module's `account_mail.rs` is the example. |
| `mail_templates()` | The email templates the module offers on the current site (`template_mail::Template`: key, name, whether it's marketing), for code that sends by key, such as plugins. |
| `mail_audiences()` | Audiences of people on the current site who agreed to marketing email (`template_mail::Audience`: key, label, size). The newsletter's are `newsletter`, `newsletter:<locale>` and `newsletter:audience:<id>`. |
| `send_template(mail)` | Sends a template email the module can send and says how many emails it queued, or `None` to leave it to the next module. The email module answers for addresses, the newsletter for audiences. |

**`TextHooks`**: text messages the module sends for the others (`support::texts`).

| Method | What the core does with it |
| --- | --- |
| `sends_texts()` | Whether the module sends text messages for the others; forms offer a phone number only when one does. |
| `send_text(text)` | Sends a text message, or says why it didn't (`texts::Outcome`); `None` leaves it to the next module. The sms module is the example. |

**`DashboardHooks`**: what the module adds to the admin overview. Only asked while the module is on.

| Method | What the core does with it |
| --- | --- |
| `dashboard(user)` | A card on the admin overview: a future yielding the data (or `None`, to leave it out), shown by the module's `resources/js/admin/DashboardCard.vue` as its `data` prop, and refreshed whenever content changes. Check permissions here. The pages module's approval queue is one. |
| `overview_tiles(user)` | Counts at the top of the overview, after Users, in install order: `Tile { label, value, icon, to }`, with `to` set only when the person may open the list. Asked again whenever content changes. The pages module's Pages and Published are two. |
| `activity_link(subject_type, id, user)` | Where an audit entry about one of the module's subjects leads from the overview's recent activity, or `None` when it's gone or the person may not open it. The pages module links `page` entries to the editor. |

**`SeedHooks`**: content the module adds to a fresh database. Asked of every installed module, in install order.

| Method | What the core does with it |
| --- | --- |
| `seed()` | What the default seeder (`laravel db:seed`) adds, such as the pages module's welcome page. Runs on every seed, so skip what's there. Default: nothing. |
| `demo()` | Demo content for `laravel db:seed demo` and the start of a showcase, after the demo accounts exist (look them up by email, such as `demo-admin@example.test`). Asked in install order; refused in production. The pages module adds its pages, a global and the menus' links. Default: nothing. |
| `showcase()` | Fills the module's tables with made-up data in [showcase mode](features/showcase.md), after the people and every module's `demo` content, in install order (the pages module's blog comes before the comments on it). Default: nothing. |

### Page hooks

What a module adds to pages is a second trait, the pages module's `cms_module_pages::hooks::PageHooks`, which the module implements and registers in `extend`. The module depends on the pages module: `cms-module-pages = { path = "../pages" }` in its Cargo.toml and `"requires": ["pages"]` in `module.json` (`npm run make:module -- reviews --block` writes both).

```rust
use cms_kernel::modules::{Extensions, Module};
use cms_module_pages::hooks::{Block, PageHooks};

impl Module for Reviews {
    // name, enabled, routes, …

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }
}

impl PageHooks for Reviews {
    fn blocks(&self) -> &'static [Block] {
        BLOCKS
    }
}
```

Every method has a default.

| Method | What pages do with it |
| --- | --- |
| `serves_home()` | `true` when the module serves the site's home page `/` itself (from `routes()`, where `role.serves_site()`); the pages module then leaves out its own home page, while the module is switched on. Default: `false`. Only one enabled module should claim it. |
| `content_types()` | Content types the module adds, stored like pages, with an admin list and editor at `/admin/content/{key}` and served under their prefix. See [Content types](content-types.md#a-modules-own-type). |
| `page_fields()` | Extra fields on every page, in a section of the page form under the module's name. Read them with `cms_module_pages::hooks::fields::of(page_id, "<module>")`; the site page gets them as the `fields` prop. |
| `page_fields_now()` | Groups of page fields added while running, each `page_fields::Group { name, title, fields }` stored and read like a module's (the plugins module adds one per plugin on the site). Restoring a revision leaves the values of groups not declared at the time alone. |
| `blocks()` | Blocks authors write in page bodies as fenced blocks, like the core's `hero`. Rendered on the server and sanitized with the rest of the body. |
| `block_types()` | How the admin's visual editor offers the module's blocks: a menu name, an icon and a form (`BlockType`). A block left out is edited as its fence's text. |
| `block_types_now()` | The same for the blocks known only while running. The plugins module lists each plugin's blocks, with a form from their example. |
| `block_now(kind, source)` | The HTML of a block known only while running, such as a plugin's, or `None`. Core and `blocks()` kinds win. |
| `is_block_now(kind)` | Whether `kind` is one of those blocks. Asked for every fence that isn't a core or module block, so answer from memory; by default it calls `block_now(kind, "")`. |
| `content_checks(&content)` | Problems in a page or entry, listed in the editor's Checks panel with the core's. See [Content checks](#content-checks). |
| `editor_panel(page, user)` | A panel in the page and entry editors: a future yielding the data (or `None`, to leave it off that page), shown by the module's `resources/js/admin/EditorPanel.vue` with `data` and `page-id` props. Check permissions here. The previews module's links are one. |
| `editing_session(page, user)` | Shares the page's editor between the people in it instead of its lock: data for the module's `resources/js/admin/EditingSession.vue`, which binds the form to a shared document (the contract is in the pages module's `lib/shared-editing.ts`), or `None` for the lock. The first switched-on module that answers wins. A save from it names the session: `session_saving(page, user, save)` may refuse it and gives the version it's checked against, and `session_saved(page, user, save, proposed)` is told after. The co_editing module is the example ([Co-editing](features/co-editing.md)). |
| `page_section(page)` | Data for the module's section under a live page on the site, rendered by its `resources/js/site/PageSection.vue`; `None` leaves it off. See [Page sections](#page-sections). |
| `share_image(page)` | A share image (`og:image`) the module draws for a live page with none of its own. The first switched-on module that answers wins; with none, the page gets the site's (`Module::share_image`). The og_images module's cards are the example. |
| `language_addresses()` | How addresses name languages: `LanguageAddresses { prefix_default, names }` gives the default language a prefix too, or a language another name than its code (`ja` → `jp`). The pages module builds and serves every address with them and redirects the other forms. The first module that answers wins; the routes module is the example ([Addresses](features/addresses.md)). Asked for every address built, so answer from memory. |
| `slug_rules()` | The rules for slugs made from titles (`SlugRules { max_length, fallback, skip_words }`), as a future: the editor's suggestion, the AI assistant, imports. The first module that answers wins; with none, the built-in rules. |
| `describe_page(page, trail)` | Adds to the head of the home page (`page` is `None`) or a live page, through `laravel::head`; never asked for drafts staff preview. The seo module's structured data is the example. |

### Media hooks

What a module adds to the media library is the media module's `cms_module_media::hooks::MediaHooks`, registered the same way: `extensions.add::<dyn MediaHooks>(self)` in `extend`, with `cms-module-media = { path = "../media" }` in Cargo.toml and `"requires": ["media"]` in `module.json`. Both methods have a default.

| Method | What the library does with it |
| --- | --- |
| `media_uses()` | Places on the current site that use media-library files, for the library's **Used in** and its unused filter: each a `MediaUse { label, url, texts, ids }`, with the text to search for file addresses (Markdown, field values) and ids named outright (a share image). Asked only while the module is on. The pages module's page bodies, fields and share images are the example. |
| `image_providers()` | Image services that resize media-library images, chosen by name with `IMAGE_PROVIDER`. Each implements `ImageProvider`: `name`, `check` (why its settings can't work), `url(&Resize)` (crop, focal point and source come with it) and `origin` (for the CSP, which takes only `https://` origins). Asked while the module is installed, on or off. The image_providers module's are the examples. |

### OAuth hooks

A module whose server takes the [oauth module](features/oauth.md)'s tokens implements `cms_module_oauth::hooks::OauthHooks`, registered with `extensions.add::<dyn OauthHooks>(self)` in `extend`, with `cms-module-oauth = { path = "../oauth" }` in Cargo.toml and `"requires": ["oauth"]` in `module.json`. Asked only while the module is on.

| Method | What the sign-in does with it |
| --- | --- |
| `oauth_resource()` | The server's path, such as `/api/mcp`. A sign-in naming it as its `resource` is for this server, and its code only gets tokens for it. |
| `oauth_scopes()` | Every scope it knows (switched-on modules can add to them, as the API's do), listed in the discovery document. A sign-in that names no resource goes to the server that knows its first scope. |
| `oauth_default_scope()` | Optional. The scope for apps that ask for none; the first server with one gets the sign-ins that name nothing (the mcp module's). |
| `oauth_consent(client, user, asked)` | What `user` may let the app `client` do: a `Consent` with the scopes the consent screen lists (each `optional` or not) and where to disconnect it, or why they can't connect it. `client.is_registered()` and `client.allowed_scopes()` say whether staff registered it and for what. Asked again when they approve. |

The server then checks each request with `cms_module_oauth::tokens::authenticate` and that the connection `holds` its scope. The mcp module's [scopes.rs](../modules/mcp/src/scopes.rs) takes any app; the api module's [apps.rs](../modules/api/src/apps.rs) only apps staff registered.

### Permissions

Check a module permission like a core one: `require_permission(MANAGE)` on routes, or `user.can_do(MANAGE).await?` in a handler, with `pub const MANAGE: Permission = Permission::Module("reviews.manage");`. In Vue, `page.props.auth.permissions.includes('reviews.manage')`. Translate the label in the module's `lang/<locale>/server.json` (`messages`). Roles store permission keys, so removing a module leaves its keys in the roles that had them; they grant nothing until it's added back, and editing such a role meanwhile keeps them.

### Settings

```rust
const SETTINGS: &[Setting] = &[
    Setting::text("heading", "Heading").default("Reviews"),
    Setting::long_text("intro", "Introduction").help("Shown above the reviews."),
    Setting::toggle("moderate", "Hold new reviews for approval"),
    Setting::number("per_page", "Reviews per page", 5, 50, "10"),
    Setting::choice("order", "Order", &[("newest", "Newest first"), ("best", "Best rated first")]),
];

// In a handler:
let settings = cms_kernel::modules::settings::of("reviews".to_owned()).await?;
let per_page = settings.number("per_page");
```

The core draws the form from these declarations ([src/modules/settings.rs](../src/modules/settings.rs)) and checks every value against them when it's saved: text and long text up to 255 and 5,000 characters, numbers in their range, choices from their list. A key or password is a `Setting::secret("api_key", "API key")`: it's stored encrypted with `APP_KEY`, the form only learns whether one is saved, a blank field keeps it, and `false` removes it; read it with `settings.secret("api_key")`, which is `None` when none is saved or `APP_KEY` changed (the ai module does this). Mark the settings that say where a secret is sent (an address, a provider) with `.destination()`: when one of them changes, a saved secret has to be entered again or removed, so someone who may change settings but can't read the key can't send it to a server of their own. For a list that depends on the build or the database, `Setting::choice_from("body", "Body font", fonts_on_offer, "inter")` asks `fonts_on_offer` (a `fn() -> Vec<(String, String)>`) each time, and always accepts the default (the fonts module does this). Values are stored in the `settings` table as `<module>.<key>`; until someone saves one, and when a saved value no longer fits (a narrowed range), the default applies. Labels, help and option names are translated like the permission labels.

### Checks

A module reports problems in its configuration the way the core does, from `checks`:

```rust
fn checks(&self, config: &Config) -> Vec<Check> {
    let mut checks = Vec::new();
    if config.section::<ReviewsConfig>().api_key.is_empty() {
        checks.push(Check::error("REVIEWS_API_KEY is empty"));
    }
    if laravel::config().section::<laravel::config::queue::Queue>().default == "sync" {
        checks.push(Check::warning("reviews are fetched in the background: run a queue worker"));
    }
    checks
}
```

Each result is labelled with the module's name and shows up in three places: the startup logs (in every environment, `warn` or `error`), `laravel doctor` (as `⚠ Module reviews: …` or `✗ Module reviews: …`; an error makes it exit 1, like a failing core check) and the "Module checks" card on Admin → System. A module that's switched off isn't asked; it's listed once as "installed but switched off". The examples module warns when `EXAMPLES_ENABLED` is on without `APP_DEBUG`.

### Admin → Modules

Staff with `system.manage` see every installed module on Admin → Modules: its `description`, `version` and `cms` range from `module.json`, whether it's switched on and which `env` variables do it, its checks, its permissions, the `tables` it owns and a link to its settings panel. The page is read-only: add and remove modules with `npm run module:add` / `module:remove` and rebuild. `build.rs` embeds each `module.json` (`modules::MANIFESTS`), so the page works where `modules/` isn't shipped.

### Blocks

Blocks, page fields, page sections and content checks are [page hooks](#page-hooks): they go in the module's `impl PageHooks`.

```rust
const BLOCKS: &[Block] = &[Block {
    kind: "reviews",
    render: reviews,
    classes: &[("div", &["reviews-block"])],
}];

fn reviews(source: &str) -> String {
    let fields = Fields::parse(source); // `key: value` lines, as the hero takes them
    format!(r#"<div class="reviews-block"><p>{}</p></div>"#, escape(fields.get("title").unwrap_or_default()))
}
```

Give the admin's visual editor a form for it, or it edits the block as its fence's text:

```rust
fn block_types(&self) -> Vec<BlockType> {
    vec![BlockType::new("reviews", "Reviews").icon("i-lucide-star").field("title", "Title", BlockInput::Text)]
}
```

An author writes ```` ```reviews ```` … ```` ``` ```` in a page body, and the editor preview, the site and the feeds show what `render` returns in its place. `render` gets the fence's text and runs while the page renders, so it's synchronous and can't read the database; put what it needs in the fence, or in a [page field](#page-fields). Escape every value with `escape`.

The output goes through the same allowlist sanitizer as the rest of the body ([modules/pages/src/support/markdown.rs](../modules/pages/src/support/markdown.rs)), so scripts, event handlers, inline styles, `javascript:` links and unknown tags are dropped whatever the module writes, and the CSP nonce model is untouched. Classes are dropped too, except those the block lists in `classes`, per element, each starting with the module's name and a dash. Images get `srcset` from the media library like any other. A kind is lowercase letters, digits, `_` and `-`; one the core or an earlier module uses is ignored with a warning. Once the module is removed its fences show as code samples.

### Page fields

```rust
const PAGE_FIELDS: &[Setting] = &[
    Setting::toggle("featured", "Feature this page"),
    Setting::choice("tone", "Tone", &[("calm", "Calm"), ("bold", "Bold")]),
];

// In a handler:
let fields = cms_module_pages::hooks::fields::of(page.id, "reviews").await?;
let featured = fields.toggle("featured");
```

The same declarations and kinds as settings. The page form shows a section per module, the save checks every value (errors are keyed `fields.<module>.<key>`) and stores it in `page_fields` (page, module, key, value). The site's page component gets `{ module: { key: value } }` as `fields`, with defaults for what was never saved. Edits that wait for approval carry the title, slug, excerpt and body only; fields change when someone who can publish saves. A removed module's values, and those of a field a module no longer declares, stay in the table and are never read. Blocks and fields work whenever the module is installed, switched on or not, so content doesn't change shape with an env var.

### Page sections

A module can show a section under every live page on the site, such as the comments module's thread and form. `page_section` returns the section's data, or `None` to leave it off that page; the module's `resources/js/site/PageSection.vue` gets it as its `data` prop and renders under the body (and tags) of each page and post:

```rust
fn page_section<'a>(&'a self, page: &'a Page) -> SectionFuture<'a> {
    Box::pin(async move {
        let reviews = Review::query().filter(Review::page_id.eq(page.id)).get().await?;
        Ok(Some(json!({ "reviews": reviews })))
    })
}
```

It runs on every view of the page, after the cached parts are built, so it may read the database and change from one request to the next. It doesn't know who is looking: the component reads the signed-in user from the shared props, and the module's own routes check again. It runs only while the module is switched on, and never for a shared preview link. The site gets `{ module: data }` as the page's `sections` prop.

### Content checks

```rust
fn content_checks(&self, content: &Content) -> Vec<Problem> {
    content
        .select("p")
        .iter()
        .any(|p| p.text().collect::<String>().contains("TODO"))
        .then(|| Problem::warning("reviews-todo", "The body has a TODO left in it.", "Finish it before publishing."))
        .into_iter()
        .collect()
}
```

`content.html` is the body as the site renders it (a `scraper::Html`), `content.select(css)` finds elements in it and `content.draft` has the title, excerpt and search fields. A `Problem::error` makes publishing ask first, or fail where the site blocks publishing with errors; a `Problem::warning` is only listed. Name rules `<module>-<what>`, and put the message and hint in the module's `lang/<locale>/server.json`; `:name` placeholders are filled from `.with("name", value)`. Only modules that are switched on are asked. The rules run synchronously; the examples module's `examples-placeholder` is a working one ([content.md](content.md#checks-before-publishing)).

Everything else is found the way the core's own code is: `#[derive(Event)]` events, `#[derive(Section)]` config sections (`#[env(..)]` settings), ts-rs types (`#[ts(export)]` writes to `resources/js/shared/generated`). Route names come from the handler's path: [scripts/generate-routes.mjs](../scripts/generate-routes.mjs) takes the module's name from the crate (`cms_module_<name>::`) and joins the rest with dots, so the examples crate's `cms_module_examples::admin::chat::index` is `route('examples.admin.chat.index')`.

### Email

A module's email is a `Mailable` in its own code, written in the recipient's language with `i18n::translate`. Modules have no views of their own, so they use the core's: `mail.verify-email` for a heading, a sentence and a button (the newsletter's confirmation), and `mail.markdown` for a body made from Markdown, passed sanitised with `with_html("body", …)`, with optional fine print and link below it. Both put the site's name at the top, linked to the public site (`SITE_URL`), whichever service sends them; links in the body are the module's to make absolute, to the site or the admin as the reader needs. Email that staff should be able to restyle and edit goes through the `email` module's templates instead (`cms_module_email::sending::send`, as the newsletter's campaigns do; see [Email templates](features/email.md#for-developers)). Queue it with `mail::to(…).queue(…)`, and test it with `mail::fake()`.

## Database tables

Migrations in `database/migrations/` run with the core's, in name order, once the module is installed (whether or not it's switched on). Add one with `npm run make:migration -- create_reviews_table --module=reviews`, or a table with its model (`make:model -- reviews body:text --module=reviews`) or with admin screens too (`make:resource … --module=reviews`). Names are shared with the core's and other modules', since all are recorded in one table, so the generator refuses a duplicate. List the tables in `module.json` `"tables"`. Removing a module leaves its tables and their migration records; adding it back runs only migrations that haven't run.

## The frontend half

- **Pages.** Never name a page prop like a shared one (`messages`, `status`, `modules`, `locales`, `auth` and the rest of `SharedProps`): it would replace it on that page. A test checks every `props! { … }`.
- **Pages.** `resources/js/<bundle>/pages/` works like the core's: `admin/examples/Index.vue` is the component `admin/examples/Index`. A page with the same name as a core page or another module's fails the build. Import core code with `@/`, the module's own files with relative paths, and another module's with `@modules/<name>/…` (only from a module that `requires` it): the newsletter's campaign editor takes the pages module's `MarkdownEditor` from `@modules/pages/resources/js/admin/components/MarkdownEditor.vue`.
- **Admin sidebar.** `resources/js/admin/nav.ts` default-exports a `ModuleNav` ([modules/admin/resources/js/admin/modules.ts](../modules/admin/resources/js/admin/modules.ts)): given `t` and the shared props, the entries to show. The site's own staff pages (`npm run make:page -- admin/…`) get theirs the same way from its own `resources/js/admin/nav.ts`, shown after the modules'. Hiding an entry is for tidiness; the server still checks access on every route. Keep the sidebar short:
  - Main entries come after the core's Users and Roles. An entry for content editors work on gets `content: true` and goes at the top, before Users, in install order: the pages module's Pages, Posts, content types and Globals. `content: 'last'` puts one after those whatever the install order, as the media module's Media is.
  - A module with several screens shows one main entry with a submenu: give the entry `children` (list its own screen too, usually first, by a name other than the entry's, so the submenu doesn't open with the same word twice). The submenu opens on its screens. The redirects module (Rules and 404 log) and the newsletter (Subscribers and Campaigns) do this.
  - A module with a single, occasional screen can file it under one of the core's groups instead, with `under: 'settings'` or `under: 'system'`. Webhooks sit under Settings, CSP reports, Import and Examples under System.
  - Or under another entry, by its address: `under: '/admin/pages'` (the pages module's) or `under: '/admin/messages'` (another module's). That entry gets a submenu with its own screen first, named by the entry's `ownLabel` (Pages → All pages, Messages → Inbox). Calendar and Broken links sit under Pages, Forms under Messages. If the target isn't shown (its module is off, or the person can't open it), the entry is a main one after all.
  - Every link, submenus included, is also in the command palette (Ctrl+K).
- **Command palette.** `resources/js/admin/commands.ts` default-exports a `ModuleCommands` ([modules/admin/resources/js/admin/modules.ts](../modules/admin/resources/js/admin/modules.ts)): given `t`, the shared props and `go` (close the palette and visit a URL), a `search` the palette runs as staff type, shown as a group of its own, and `actions` for its Actions group. It runs in the palette's setup, so it can use `useHttp`. The pages module's finds pages by title and offers "New page".
- **Translations.** Strings a module's pages pass to `t()` may be in the core catalogs or in its own `lang/<locale>/`. The server merges them, and the core's wording wins on a clash. `npm run translations:check` checks module strings too.
- **Styles and icons.** Tailwind and `<Icon>` scan `modules/` like the core's folders.

A module can add an item to the site's footer with `resources/js/site/FooterItem.vue` (no props; it reads what it needs from the shared props and decides itself whether to show). The consent module's **Privacy choices** link and banner are one.

### Field inputs and views

A module can give a content field kind its own input in the admin and its own view on the site with `resources/js/admin/fields/<kind>.vue` and `resources/js/site/fields/<kind>.vue`, such as `fields/location.vue`. The pages module uses it instead of its own for that kind, and falls back to its own when no installed module has one (the first module in install order wins). The input gets `field` (a `ContentField`) and `disabled`, and `v-model` for the value; the view gets `field` (a `ShownField`). The maps module's map picker and map are the example.

A module can offer another way to sign in under the login form with `resources/js/site/LoginOption.vue` and `resources/js/admin/LoginOption.vue` (no props; each decides from the module's shared props whether to show). Each gets `on` (`login`, or `register` on the site's sign-up page) to decide where it belongs. The passkeys module's **Sign in with a passkey**, the magic_links module's **Email me a sign-in link instead** and the social_login module's **Continue with …** buttons are three. They show in install order.

A module whose editors pick icons for content lists the names they may pick in `content_icons.json` at the module's root (`["lucide:house", …]`). The build bundles every installed module's list, so the icons exist even though no code names them; the module's own code checks a chosen name against it, and the admin's `<IconPicker :icons>` offers it. The menus module's is the example.

A module can list its own pages in the account settings with `resources/js/site/settings-nav.ts` and `resources/js/admin/settings-nav.ts`, which default-export a `ModuleSettingsNav` (see [resources/js/site/modules.ts](../resources/js/site/modules.ts) and [modules/admin/resources/js/admin/modules.ts](../modules/admin/resources/js/admin/modules.ts); the admin's entries also take an `icon`): given the translator and the shared props, the entries to show. They sit between two-factor and sessions unless an entry gives an `order` (`settingsOrder` in [resources/js/shared/settings-order.ts](../resources/js/shared/settings-order.ts): profile 10, password 20, two-factor 30, modules 50, sessions 80, your data 90); entries with the same order keep install order. The passkeys module's "Passkeys" and the api module's "API tokens" are two.

## Testing a module

`tests/mod.rs` is compiled into the `modules` test crate ([tests/modules.rs](../tests/modules.rs)) while the module is installed, so `cargo test` runs it with the rest and `cargo test --test modules` runs only modules. Tests are ordinary feature tests with `#[laravel::test]` and `app::testing::configure()`, plus shared helpers from `app::testing` so tests don't repeat setup:

- `with_module("reviews", false)` — a test app builder with `REVIEWS_ENABLED` set; finish with `.create()`, or add more `.with_env(..)` first.
- `staff_with(&["admin.access", "reviews.manage"]).await?` — a staff user with two-factor in a new role granting exactly those permissions (core or module ones).
- `sudo()` — session values with the password just confirmed: `.with_session(sudo())` for routes behind password confirmation.
- `set_module_setting("reviews", "intro", "Hi").await?` — stores a module setting as if staff had saved it. The module's props are under `modules.<name>` in `assert_inertia()`, and its policy origins show in the `content-security-policy` header when `APP_DEBUG=false`.

CI removes every module, checks that the core alone builds, passes its tests and type-checks, then adds them back and checks the committed files come back unchanged.

## Not modules yet

Still to come: modules from outside this repository (a git or crates.io dependency instead of a folder in `modules/`), now that the kernel is its own crate (`cms-kernel`). The rest of the kernel's features become modules in 2.0 ([the plan](plans/everything-a-module.md)). Pages and the media library are modules since 2.0 (`modules/pages`, `modules/media`), with their models, routes, screens and migrations, and so are the account pages and the user and role screens (`modules/accounts`) and the admin panel (`modules/admin`); the kernel keeps `User`, `Role`, signing in and the settings, sites and audit log those screens show.
