# Changelog

Notable changes to this CMS. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/) as described in [docs/upgrading.md](docs/upgrading.md). Changes that need something from you when upgrading are listed under **Upgrade notes**.

## [Unreleased]

- Email: a suppression list, bounce handling and the sending log (step 3 of the email plan, docs/features/email.md). Every template email checks the site's suppression list, kept as hashes of addresses: marketing email stops for anyone who unsubscribed, and all email stops after a hard bounce, a spam complaint or repeated soft bounces (3 in 30 days by default). Marketing email without an unsubscribe link of its own gets the module's, a signed `/email/unsubscribe/<token>` page that asks before it unsubscribes, from "only emails like this one" or "all marketing email", and takes mail apps' one-click unsubscribe. Signed bounce and complaint webhooks from Resend, Postmark, Mailgun, SendGrid and Brevo at `/email/webhooks/<provider>`, and for SMTP a bounce mailbox read over IMAP every 10 minutes (`email:bounces`). New permission `email.manage` for **Admin → Email → Sending log**, **Suppressions** and **Bounces**, and an overview card with the week's sends and bounce rate. The log is in people's data export, deleted with their account (suppressions stay, as hashes), and pruned after 90 days (`email:prune`).
- **Upgrade notes:** a migration adds the `email_suppressions` and `email_bounce_settings` tables and a `provider_message_id` column to `email_sends`. `sending::send` no longer refuses marketing email without an `unsubscribe_url`: it adds the module's link. A send to a suppressed address returns `Ok` with a `suppressed` log entry, not an error.
## [1.7.0] - 2026-12-11

WebAssembly plugins: plugins with code, sandboxed in Wasmtime, that add blocks, checks, routes, AI tools, schedules, admin screens, page sections and fields, keep records and write drafts through the editing rules, started with `npm run make:plugin`. Also an email module with MJML templates, showcase mode for a public demo, and Railway in one command.

- New `email` module, the first step of the email plan: email templates written in MJML and compiled to responsive HTML on the server (`mrml`), under **Admin → Email** (permission `email.templates`). The editor shows a live preview at desktop and mobile width with sample values, problems by line and warnings (missing alt text, Gmail's 102 KB clip); every save is a version in one language, and old versions can be restored. Templates use the site's email style (logo, colours, font, buttons, width, footer and postal address, under Admin → Settings → Email) through `{{ style.* }}`, and each site starts with a Message and a Newsletter template in the look it picks. Modules send a template by its key with `sending::send`: rendered in the recipient's language, logged in `email_sends` with a hash of the address rather than the address, and sent from the queue within `EMAIL_PER_MINUTE` per site, with a plain-text part and, for marketing email, one-click unsubscribe headers. AI tools `email_templates`, `email_template_check` and `email_template_save`; an Email templates demo in the examples module (docs/features/email.md).
- Showcase mode starts in the Docker image: it seeded without `--force`, and with the image's `APP_ENV=production` the seeder asked for a confirmation no one could give.
- The Docker image includes everything in `public/` (icons, `robots.txt`, images a site adds), not only `favicon.ico`; the built bundles still go on top.
- Faster first paint: the font CSS (a few KB) is inlined in the nonce'd `<style>` of every page instead of linked as a second render-blocking stylesheet. Its font URLs still follow `ASSET_URL`.
- `npm run make:plugin -- <id>` starts a plugin: `plugin.json` with a setting and a block, and Rust code on the SDK that renders the block, draws an admin screen keeping notes in records and runs daily, with a README on building, packing and signing. It's its own project (the SDK comes by path here, from the CMS version's tag elsewhere) and packs as it is, which CI checks. `--no-code` writes a block template instead.
- Plugins can write content: with the new `write` capability, code creates drafts and changes pages, posts and entries (`create-draft` and `update-draft` in `cms:plugin@1.0.0`, `content::create_draft` and `content::update_draft` in the SDK) as the staff member using it, only while they act through its admin screen or AI tools, and by their role's rules and the editor's checks. A plugin never publishes: changes to a live page always wait for approval, and live posts and entries can only be changed in the editor. The audit log names the plugin (`plugin.wrote`). The countdown example drafts a page for each date (docs/features/plugins.md#writing-content). New `editing::update_for_review` for changes made on someone's behalf. **Upgrade note:** rebuild plugins with code against the new SDK to use it; existing plugins keep working.
- Railway in one command: `npm run railway` links or creates the project, makes the media and backup buckets, generates the secrets once (and keeps them on later runs), applies `deploy/railway/railway.ts` and prints the DNS records for your domains (docs/deployment.md#railway). The default lean preset runs site, admin, SSR and the scheduler with Postgres and no worker, Redis or Reverb; `--preset full` adds them. A small Bun function, `deploy/railway/media-proxy.ts`, serves the private media bucket. Railway builds the new `docker/railway/*.Dockerfile`, the repository's Dockerfiles without the cache mounts Railway refuses (`npm run railway:dockerfiles`, checked by CI).
- `docker/ssr.Dockerfile` builds again: it copied a file that moved to the modules and missed `cms.ui.json`. A check now keeps its frontend stage the same as the Dockerfile's.
- **Upgrade notes:** `deploy/railway/railway.ts` is rewritten for `npm run railway` and no longer reads Railway shared variables. An existing Railway project keeps working as it is. To move it over, compare with `npm run railway -- --plan` first: the buckets and services have new names (`<name>-media`, `<name>-backups`, `media`).
- Showcase mode: `SHOWCASE_MODE=true` runs the CMS as a demo on made-up data in a temporary SQLite file, rebuilt on every start. People sign in with the demo accounts the sign-in page lists, browse every screen, and every change is refused with a notice (docs/features/showcase.md). New `showcase` seeder, and a `Module::showcase` hook for modules' own fake data (comments and contact messages fill theirs). The static export of the plan comes later.
- Plugins can add page fields: `page_fields` in `plugin.json`, declared like settings, show in a section of the page form under the plugin's name on the sites it's on, are checked on save, reach the site as `fields.<id>`, and are carried by approvals and revisions. Plugin code gets the values of its own fields as `plugin-fields` on each page. The admin's plugin page lists them. In the countdown example, a page field decides which pages show the next date. New `Module::page_fields_now` hook for groups of page fields added while running; restoring a revision now leaves alone the values of groups not declared at the time (a plugin switched off, a removed module) instead of deleting them. **Upgrade note:** `cms:plugin@1.0.0`'s `page` record gains `plugin-fields`, so rebuild plugins with code against the new SDK.
- Plugins can show a section under live pages on the site: with `"section": true` in `code`, the new `page-section` export (`Plugin::page_section` in the SDK) gets the page and returns HTML, which the CMS cleans like page bodies and shows under the body. The admin's plugin page says when a plugin does this, and adding it in an update needs the plugin switched on again. The countdown example shows the next date under posts. New `cms_kernel::support::markdown::clean` cleans HTML with the page body's allowlist. **Upgrade note:** `cms:plugin@1.0.0` gains the export, so rebuild plugins with code against the new SDK (it answers none by default).
- Plugins can keep records about a person: `user_records` in the SDK (`user-record-get`, `-put`, `-delete` and `-list` in `cms:plugin@1.0.0`, with the `records` capability) stores them by user id, apart from the plugin's site-wide records. They appear in that person's data export under `plugins` and are deleted with their account, and a plugin can only keep them about users who exist. The countdown example notes who added each date. **Upgrade note:** a migration adds `user_id` to `plugin_records` (0 for existing rows).
- Dependencies: `resvg` 0.51 (share cards and app icons pass their fonts through a resolver now) and `ed25519-dalek` 3 (plugin signatures, no change needed).
- The CMS is now **Crustalis**, at [Trinity-GK/crustalis](https://github.com/Trinity-GK/crustalis). The Rust package and binary are `crustalis`, Compose builds `crustalis:latest` and `crustalis-ssr:latest`, the MCP server introduces itself as `crustalis`, and error reports carry the release `crustalis@<version>`. The MCP docs and settings page name AI assistants generically, and a new token comes with the `Authorization` header to send.
- **Upgrade notes:** anything that runs the binary by path (`target/release/laravel-rust-cms`, `laravel-rust-cms.exe`) now runs `crustalis`; the Docker image still installs it as `/usr/local/bin/app`. Compose's default image names change, so `docker compose build` makes new images (set `APP_IMAGE` and `SSR_IMAGE` to keep your own). Error tracking groups the new release name separately. A site's `upstream` remote can move to `https://github.com/Trinity-GK/crustalis.git` (the old address now redirects to a private repository).
- Plugins with code can hear page events: `page.created`, `page.updated`, `page.deleted` and `page.went_live`, listed in `code.events` (with the `content` capability) and delivered from the queue after the change is saved, on the page's site. The countdown example counts the pages that went live.
- Plugins can have code: a WebAssembly component of the new, versioned interface `cms:plugin@1.0.0`, run in Wasmtime with a fuel, time and memory budget per call and nothing the admin didn't approve. Code renders blocks, checks drafts before publishing, answers `/plugins/<id>/…` with JSON, text or CSV, offers AI tools (through the new `plugins_call` tool) and runs hourly or daily; it may keep its own records, read published content and make HTTPS requests to the hosts it lists. Admin → Plugins shows what a plugin's code may use and do before it's switched on, and an update asking for more is switched off. Write plugins in Rust with the `cms-plugin` SDK (`modules/plugins/sdk`); `plugins:pack --code` adds the compiled code. Code can also add admin screens and an overview card, described as JSON and drawn by the admin's own components: text, figures, tables, forms and buttons, with no plugin script in the admin. The countdown example uses every part (docs/features/plugins.md).
- A plugin's sidebar icons must now be one of the content type icons, which the admin bundles; others were fetched at runtime and blocked by the admin's security policy. The list gains `timer`, `clock`, `chart-column`, `puzzle`, `mail` and `list-checks`.
- **Upgrade notes:** a migration adds the `plugin_codes` and `plugin_records` tables. Packages may now be 5 MB. New `Module::is_block_now` hook, with a default that keeps today's behaviour. The plugin tests need `rustup target add wasm32-unknown-unknown`.

## [1.6.0] - 2026-12-11

Content modelling and declarative plugins: content types, fields and globals defined in the admin, and signed plugins that add settings, permissions, blocks, links and translations without a rebuild. Sites can also bring their own admin.

- Plugins: the new `plugins` module installs signed packages from **Admin → System → Plugins** without rebuilding. A plugin adds settings, permissions, page blocks (logic-free templates, sanitized like page bodies), sidebar links, translations of its labels and allowed origins, and runs no code. Staff with `plugins.install` upload and remove packages for every site; staff with `plugins.manage` switch them on per site and fill in their settings. An update that asks for more is switched off until it's reviewed again. Every process picks up a change within 5 seconds. Packages are signed with ed25519 (`plugins:keygen`, `plugins:pack`) and checked against `PLUGINS_TRUSTED_KEYS`. AI assistants get `plugins_list`, `plugins_switch` and `plugins_configure`. An example plugin is in `modules/plugins/examples` (docs/features/plugins.md).
- The security policy of a site page now includes the origins read for that page's site (a plugin's, the consent module's active scripts). Before, a second site's page got the default site's.
- **Upgrade notes:** a migration adds the `plugins` and `plugin_sites` tables; add `plugins` to `cms.modules.json` to use it (it's in no preset). New `Module` hooks with do-nothing defaults: `configure`, `booted`, `block_now`, `permissions_now`, `translations_now` and `translate_now`. `modules::is_https_origin` is public.
- A site can replace the built-in admin with its own and keep every module: `cms_kernel::admin::replace(routes)` mounts your routes at `/admin` behind the staff guards. The kernel's and modules' admin screens are left out, and modules' site pages, API, permissions, settings, content types and AI tools stay (docs/custom-admin.md).
- **Upgrade notes:** `AppRole::serves_admin()` now means "serves the built-in admin", false once it's replaced; `AppRole::answers_admin()` says whether the process answers `/admin` at all. Modules should register their admin screens only when `serves_admin()` is true, as all of this repository's do.
- Globals: one set of fields per site, for things every page shows, such as company details, opening hours or the footer text. Defined in **Admin → Content model** with the same field kinds as types, filled in under **Admin → Globals** (new permission `globals.edit`), translated per language for their text fields, and given to every site page as the shared `globals` prop (`globals.company.phone`). AI assistants get `globals_list`, `globals_update`, `globals_define` and `globals_remove`. The demo seeds a `company` global, which `/examples` shows.
- **Upgrade notes:** a migration adds the `content_globals` table. `Permission` has a new `GlobalsEdit` variant (`CORE` now has 20), and `content_model.manage` is now labelled "Define content types and globals". Site pages' shared props have `globals`.
- Content types can be defined in the admin, per site: **Admin → Content model** (permission `content_model.manage`) adds a type with its names, address, icon and fields, groups included. It gets its own list and editor, sidebar entry, permissions (`content.{key}.view` and so on) and address on the site, in every language, and every server picks it up within seconds. Definitions are checked against fixed limits and reserved addresses; a type's key never changes, its address only while it has no items. AI assistants get `content_types_define` and `content_types_remove` (docs/content-types.md#types-defined-in-the-admin).
- **Upgrade notes:** a migration adds the `content_models` table. `content_types::added()` lists module and defined types, `content_types::declared()` the core's and every installed module's. Role permissions now include defined types' keys, so `Permission::from_key` also returns `Permission::Module` for them.
- Moving or removing a group's entry in the editor carries its validation errors with it, instead of leaving them on whichever entry takes its place.
- Content types can have repeatable groups (`FieldKind::Group`): a list of entries with their own fields, edited with add, remove and reorder, shown on the site and translated as a whole. Recipes in the examples module have an ingredients group.
- Admin → Examples has a Content modelling demo covering recipes (every field kind, translations, revisions), page fields, a content check, a block and an AI tool, and the examples docs list them. Browser tests take their ports from `E2E_PORT`, and `npm run ci` picks free ones, so two checkouts or projects can run them at once.
- AI assistants (the mcp module) reach the editorial workflow and more modules. New core tools:
  - `content_translate`;
  - `content_revisions` and `content_restore`;
  - `changes_list`, `changes_get` and `changes_review` (approve or reject waiting changes);
  - `trash_list` and `trash_restore`;
  - `tags_list`.
  New module tools: `menus_add_item` and `menus_remove_item`, `csp_reports_list`, `notifications_list` and `notifications_mark_read`, and the read-only `consent_scripts_list`. Each goes through the same code as the admin screen. A test holds every module in this repository to offering tools or being listed, with its reason, in docs/ai-assistants.md.
- **Upgrade notes:** saving translations, restoring revisions and from the trash, and approving or rejecting changes moved out of their handlers into `support::translating`, `editing::restore_revision`, `editing::untrash` and `support::reviewing`, for the admin and the tools to share.
- Fields are kept in an item's history. Revisions keep a type's fields and a page's module fields, and restoring one brings them back. A writer's changes to module fields wait for approval with the rest of the page. Translations have their own text, long-text and Markdown fields. Items of other types now have language tabs in their editor, as pages do. Before this, their Translations button opened a page screen that refused them; restoring a revision did the same.
- **Upgrade notes:** a migration adds `fields` and `module_fields` to `page_revisions` and `page_changes`, and `fields` to `page_translations`. `PageTranslation::save` takes the translation's fields (`Option<String>`) before `by`, and `Proposal` has `fields` and `module_fields`.
- Content types have nine new field kinds next to text and date: long text, Markdown, number, yes/no, choice, media (one or many files from the library), a reference to other items (of chosen types), link and colour. Each has its input in the admin and its place on the item's page; media fields count as uses of the file (docs/content-types.md#field-kinds). The examples module's recipes use them all.
- **Upgrade notes:** `pages.fields` now holds typed JSON (numbers, `true`, lists of ids) rather than strings only; text and date values are unchanged. `ContentType::check` is async and takes the submitted `Map<String, Value>` and the item's id; `ContentType::values` returns `serde_json::Value`s. Declare fields with `Field::new(key, label, kind)` (the struct literal still works). Validation messages for type fields now name the field through `:field`, so they're translated once rather than per field.

## [1.5.0] - 2026-12-11

The module ecosystem: a reference page for every module, the first modules in the registry, and CI that tests them against each release.

- The module registry lists its first two modules, each in its own repository: **readability** (editor checks for overlong sentences and paragraphs, and long bodies without subheadings) and **share_links** (share links under posts and pages, with no third-party scripts). `npm run module:search` finds them and `npm run module:add readability` installs one. Their repositories are private for now.
- `module:add` and `module:update` fetch a module's files exactly as its repository has them, so Windows' line-ending conversion no longer fails the formatting check.
- CI checks the module registry: `npm run ci -- registry` (part of `--full`) installs every module in `modules.registry.json` into a fresh checkout and runs its clippy, tests and the frontend checks, and `module:search` now rejects a malformed registry entry.
- Every module has a reference page in `docs/modules/`, generated from its manifest and code: settings, permissions, hooks, tables and where it shows up. `npm run modules:docs` writes them, `module:add` and `module:remove` run it, and CI checks they're current. A manifest can name its guide with `"guide": { "title", "path" }`.

## [1.4.0] - 2026-12-11

A smaller kernel: menus, search, consent, fonts, image services, magic links, social sign-in and Open Graph images are modules, each installed by default. Plus UI kits for the site and email delivery in the admin.

- Open Graph images are the **og_images** module, installed by default and in the `blog` and `site` presets: `/og/site.png` and the page cards work as before, and the web_app module requires it for its icons. Without it, the server no longer links resvg and pages without their own share image have none. A new module hook, `Module::share_image`, offers the fallback image.
- Magic links are the **magic_links** module, installed by default and in the `blog` and `site` presets: `/login/link` and the login pages' **Email me a sign-in link instead** work as before, and `MAGIC_LINKS_ENABLED=false` still switches them off. Modules can add sign-in options under the login forms (`resources/js/{site,admin}/LoginOption.vue`).
- Social sign-in is the **social_login** module, installed by default and in the `blog` and `site` presets, with the same `SOCIAL_PROVIDERS` and OAuth settings. A new module hook, `Module::reclaim`, removes a module's ways in when the owner of an unconfirmed address takes the account back.
- Image services are the **image_providers** module, installed by default and in the `blog` and `site` presets: `IMAGE_PROVIDER=imgproxy` and `cloudflare` work as before, and two are new: `imgix` (signed with `IMGIX_TOKEN`) and `bunny` (Bunny Optimizer). `local` stays built in. Modules can add providers with the new `Module::image_providers` hook.
- The icons editors may pick for menu links are the menus module's (`modules/menus/content_icons.json`). Any installed module can list icons for its content in its own `content_icons.json`, and the build bundles them.
- Self-hosted fonts are the **fonts** module, installed by default and in the `blog` and `site` presets: the body and heading fonts move from Admin → Settings to Admin → Settings → Fonts, and each site keeps its choice. `FONTS_ENABLED=false`, or removing the module, gives pages the visitor's system fonts.
- Module settings can offer choices that depend on the build or the database: `Setting::choice_from(key, label, options, default)`.
- The public site can use one of seven UI kits: shadcn-vue (still the default), Reka UI, Nuxt UI, PrimeVue, Vuetify, plain Tailwind, or none. `npm run setup` asks; `npm run ui:list` and `npm run ui:set <kit>` switch later. Every kit has the same components, so pages and modules work with any of them. The admin keeps Nuxt UI (docs/features/ui-kits.md).
- Email delivery in the admin: Admin → Settings → Email delivery picks Resend, Postmark, Mailgun, SendGrid, Brevo or an SMTP server, stores its key encrypted, and sends a test email, without editing `.env` or redeploying. Until one is saved, email goes out as `MAIL_MAILER` says, as before (docs/features/email-delivery.md).
- Menus are the **menus** module, installed by default and in the `blog` and `site` presets: Admin → Menus, the site's header and footer links and the `menus_get` tool work as before, and `MENUS_ENABLED=false` switches them off (the header then shows a Home link). The site layout reads them from the shared prop `modules.menus` instead of `menus`.
- Site search is the **search** module, installed by default and in the `blog` and `site` presets: `/search` and the header's magnifier work as before, `SEARCH_ENABLED=false` switches them off. Pages stay searchable in the kernel, so the index is kept either way. The route is now named `search.site.index`.
- Third-party scripts and the consent banner are the **consent** module, installed by default and in the `blog` and `site` presets: Admin → Settings → Scripts, the banner, the footer's Privacy choices link and the policy's script origins work as before; `CONSENT_ENABLED=false` switches them off. The site reads the banner's data from `modules.consent` instead of `consent`.
- Modules can add items to the site's footer (`resources/js/site/FooterItem.vue`) and CSP origins read for each request (`Module::csp_now`).
- Modules can share props that read the database or depend on the visitor's language with the new `Module::shared_props` hook.

### Upgrade notes

- Keep `og_images` in `cms.modules.json` to keep generated share cards. `support::og_images` moved to `cms_module_og_images::cards`, `PageSeo.image` is now optional (`string | null`), and the site's default share image is the shared `site.shareImage` prop rather than a fixed `/og/site.png`.
- Keep `magic_links` in `cms.modules.json` to keep sign-in links. `Cms::magic_links_enabled` and the login pages' `magicLinks` prop are gone (read `cms_module_magic_links::enabled()`), and `MagicLinkEmail` moved from `app::mail` to `cms_module_magic_links::mail`. Customised login pages should render `<ModuleLoginOptions on="login" />` where the link button was.
- Keep `social_login` in `cms.modules.json` to keep Google, GitHub and Microsoft sign-in. `Cms::social_providers`, the `socialProviders` page prop and `SocialButtons.vue` are gone (read `cms_module_social_login::providers()`, or `modules.social_login.providers` on the page), `SocialAccount` moved to `cms_module_social_login`, and the data export lists linked accounts under `modules.social_login.linked_accounts`. Customised sign-up pages should render `<ModuleLoginOptions on="register" />`.
- Keep `image_providers` in `cms.modules.json` if you use `IMAGE_PROVIDER=imgproxy` or `cloudflare`; without it the site resizes images itself and warns at startup. `ImageConfig` lost the imgproxy and Cloudflare fields (now `cms_module_image_providers::ImageServicesConfig`) and its `resolve()`; use `image_providers::provider()` or `is_local()`.
- `src/support/content_icons.json` moved to `modules/menus/content_icons.json`, and `support::content_icons` to `cms_module_menus::content_icons`; move any icons you added. A customised Dockerfile no longer needs to copy the list (it comes with `modules/`).
- Keep `fonts` in `cms.modules.json` (new installs and the `blog` and `site` presets have it) to keep your fonts; its migration moves the stored choice. `SiteSettings` loses `body_font` and `heading_font` (read `cms_kernel::modules::settings::of("fonts")`, keys `body` and `heading`), `support::fonts` moved to `cms_module_fonts::fonts`, and the `share_fonts` middleware is the module's.
- The site's UI components moved from `resources/js/site/components/ui/` to `resources/js/site/ui/shadcn/`. Imports of `@/site/components/ui/…` keep working; move any shadcn-vue components you added there too, and keep `cms.ui.json` (it says `shadcn`). The Dockerfile copies `cms.ui.json`: add it if yours is customised.
- Keep `menus`, `search` and `consent` in `cms.modules.json` (new installs and `npm run module:preset blog` or `site` have it) to keep your menus. The `menu_items` table and the `menus.manage` permission are unchanged.
- Code that read the `menus` shared prop reads `modules.menus`; `Permission::MenusManage` is deprecated in favour of `cms_module_menus::MANAGE` (the same key); `MenuItem` and `support::menus::for_site` moved to `cms_module_menus::{models::MenuItem, site::for_site}`. `Can.manage_menus` is gone; check `auth.permissions.includes('menus.manage')`.

## [1.3.0] - 2026-12-10

Editorial workflow.

- Modules can add content types: list `ContentType::new(…)` constants in the new `Module::content_types` hook and the kernel gives each an admin list and editor, a sidebar entry for people who may view it, and site addresses (`/{prefix}`, `/{prefix}/{slug}`, `/{locale}/{prefix}/{slug}`). The examples module adds recipes to show how. `content_types::all()` lists every type, modules' included; `content_types::ALL` (the core's only, now also `CORE`) is deprecated.
- Passkeys count as two-factor authentication for staff when `REQUIRE_STAFF_2FA` is on: someone who signs in with a passkey opens the admin without setting up an authenticator app. Signing in to the same account with only the password still asks for one.
- Translations keep revisions of their own: saving one (or approving a change to it) keeps the version it replaces, listed under that language's tab and restorable into it. Two people adding the first translation in a language at once no longer replace each other's: the second save is refused, as a save over a newer version already was.
- Notifications in chat: staff paste an incoming-webhook address under Admin → Notifications (Slack, Microsoft Teams, Discord or any address that takes JSON) and tick, per kind, which notices go there. The address is stored encrypted, must be public `https://`, and is posted to from the queue.
- Notifications: proposers hear when a publisher approves or turns down their change (`pages.change_reviewed`), and authors hear when a comment shows on their post (`comments.on_mine`, in the admin by default). Anyone can switch on **One email a day** under Admin → Notifications to get their notification emails as one daily digest (`notifications:digest`, at `NOTIFICATIONS_DIGEST_AT`, 08:00 by default); security notices still email straight away.

### Upgrade notes

- Run the migrations: translations' revisions (`page_revisions.locale`) and the notifications module's digest and chat tables.
- Modules that listed content types with `content_types::ALL` should use `content_types::all()`, which includes other modules' types; `ALL` still compiles, with a deprecation warning.
- New setting `NOTIFICATIONS_DIGEST_AT` (default `0 8 * * *`) for the daily digest.

## [1.2.0] - 2026-12-10

Multi-site, finished.

- Multi-site: admins manage sites under System › Sites: name, key, host names (each belongs to one site), languages, main language and whether new uploads go to the shared media library. No more SQL to add a site.
- Multi-site: languages per site. A site can offer some of the app's languages (`sites.locales`, comma-separated) and write its pages in its own default language (`sites.default_locale`); left empty, it has all of them, as before. Code reads the current site's languages with `i18n::locales()` instead of `LocaleConfig`.
- Multi-site: scheduled tasks cover every site. `cms:prune` empties each site's trash (it used to empty only the default site's), `pages:publish-scheduled` refreshes the caches of each site whose scheduled pages went live, and the link checker checks each site's links against its own pages. Site search only finds the current site's pages, and no longer shows a scheduled page before its time.
- Admin sidebar submenus. Settings (with Scripts and Webhooks) and System (with Modules, the audit log and CSP reports) are now groups, and the redirects (Redirects, 404 log) and newsletter (Subscribers, Campaigns) modules each show one entry with a submenu. A module's `nav.ts` gives an entry `children` for a submenu, or `under` to file it under a core group (`'settings'`, `'system'`) or another entry (`'/admin/pages'`). Calendar and Broken links sit under Pages, Forms under Messages, Import and Examples under System.
- `npm run ci` now runs only what your changes since main need: one test file for a change to it, a module's tests (and the tests that name it) for a module change, nothing heavy for docs. `npm run ci -- --all` runs every job as before, and `--plan` shows what would run.
- Multi-site: roles per site. Admins set someone's role on one site under Admin → Users → **Roles on each site**, in place of their role everywhere else, so an editor of one site can be a plain user on another. The site switcher now lists the sites each person works on, not only for admins, and the admin opens on a site they work on.
- Multi-site: analytics and the newsletter are per site. Each site's overview counts its own views; each site has its own subscribers and campaigns (the same address can subscribe on two sites), and newsletter emails link to the subscriber's own site. The data export lists a person's subscriptions on every site, and deleting the account removes them all.
- Multi-site: tags, the audit log, webhooks and CSP reports belong to a site too. A webhook hears only its own site's pages, and a tag of the same name on two sites is two tags.
- Multi-site: third-party scripts, redirects, the 404 log, forms and contact messages belong to a site, so each site's admin lists only its own and the same redirect path or form slug can exist on every site. Existing rows belong to the default site. Modules declare their per-site route parameters with `Module::site_scoped`, and models get the per-site hooks with `cms_kernel::site_owned!`.
- Multi-site: media per site. A site can keep its own files and folders (`sites.shared_media` off) or add them to the library every site shares (the default, and where every existing file stays). Each site's library shows its own files and the shared ones.
- Multi-site: slugs are unique per site, so `/about` can exist on every site. Translations and old addresses (the redirects kept when a slug changes) belong to their page's site too.

### Upgrade notes

- With `SEARCH_ENGINE` set to Meilisearch, Typesense or Turbopuffer, pages and translations now filter on `site_id` (and pages on `published_at`): re-index them after upgrading so search keeps working.

## [1.1.0] - 2026-12-10

Notifications and faster images.

- Every `git push` runs the quick CI checks first (formatting, lint, translations, and stale generated types or routes). `npm install` turns the hook on; `git push --no-verify` skips it.
- `npm run cms:update` brings a site made with create-cms up to a newer release: it shows the CHANGELOG since your version, merges, installs packages and runs the migrations.
- `npm run images:push` builds the site's Docker images on your machine and pushes them to a registry, so a server pulls them instead of compiling Rust. Docker Compose takes them through `APP_IMAGE` and `SSR_IMAGE`.
- Modules from other repositories: `npm run module:add github:owner/repo#v1.0.0` fetches one into `modules/` and installs it, `module:update` fetches it again, and `module:search` lists the modules in `modules.registry.json`.
- The Atom feeds (`/feed.xml` and each tag's) are now the `feeds` module, installed by default and in the `blog` and `site` presets. Switch them off with `FEEDS_ENABLED=false`.
- `IMAGE_FORMATS` picks the formats resized images are offered in: `webp` (the new default), `avif,webp` (the 1.0 behaviour), `avif` or `none`. AVIF is smaller, but slow to encode and noticeably slower to decode on phones; WebP is quick and every current browser takes it.
- Uploads and crop changes no longer make every resized copy straight away, which kept the server busy and slowed responses after each upload. `/img` makes each copy the first time a page asks for it; **Prepare sizes** on the Media page still makes them all ahead.
- Notifications: the `notifications` module (installed by default) shows staff a bell in the admin's top bar that updates live, and Admin → Notifications lists them and lets each person choose, per kind, whether they get it in the admin, by email, both or neither. The kernel sends notices when a change waits for review, a scheduled page goes live, and a password or two-factor sign-in changes (those always email); comments, the contact inbox and the link checker send their own. Modules send theirs with `cms_kernel::notices::send` and declare kinds with the `notices` hook: see [docs/notifications.md](docs/notifications.md).
- Saving a translation now follows the same rules as saving its page: it's refused while someone else holds the page's editing lock, or when the translation changed since you opened it, so two people no longer overwrite each other's work.
- Modules can put an item in the admin's top bar with `resources/js/admin/HeaderItem.vue`.
- WebP copies made on this server are now lossy (quality 80, through libwebp) instead of lossless, so several times smaller.

### Security

- The shadcn-vue command-line tool is no longer installed with the site's packages: it pinned `zod` 3 (a high advisory) and `css-what` 6 (three moderate ones). `npm run shadcn -- add <component>` fetches the pinned version when it runs.

### Upgrade notes

- If your `cms.modules.json` lists modules other than the CMS's own list (a site set up from a preset, or edited by hand), run `npm run module:add feeds` to keep the feeds. Without it, `/feed.xml` answers 404 and pages no longer link a feed.
- Images are now offered as WebP instead of AVIF with a WebP fallback. Set `IMAGE_FORMATS=avif,webp` to keep 1.0's behaviour. Either way, run `cache:clear` after upgrading so cached pages pick up the new `<picture>`. The old lossless WebP copies stay on the media disk, unused, until their image is deleted.

## [1.0.0] - 2026-12-09

The first release. The module API is stable from this release: see [docs/module-api.md](docs/module-api.md).

### Security

- The import module uses `zip` 9 and `quick-xml` 0.41, which fix published advisories: unsafe permissions and symlinks on extraction, and slow or memory-hungry XML parsing.

- A sign-in link takes back an account whose address was never confirmed, as a reset link does: the password, passkeys, 2FA and sessions someone else set up are removed (LINK-4).
- The pages screens answer 404 for posts and other content types, so page permissions can't publish, copy or delete a post (TYPE-6).
- Comment moderation only lists and changes comments on the current site's pages.
- An unsubscribe link's campaign id only counts toward a campaign that actually reached the subscriber.
- A newsletter confirmation link now opens a page with a button: pressing it confirms. Mail scanners that open links used to confirm sign-ups someone else made.
- Forms made with the form builder check Turnstile when it's configured, like the contact form, comments and the newsletter.
- API token pages are off limits while staff view the site as a customer, like the other account pages.
- Preview links stop working when the account that made them is deleted.
- The SSRF guard (webhooks, the link checker, imports) also refuses 6to4, Teredo, IPv4-compatible and site-local IPv6 addresses, and `192.0.0.0/24`.
- Data modules keep by email address (contact messages, guest comments, newsletter subscriptions) is only exported or deleted for an account whose address is confirmed. Before, an account signed up with someone else's address could download or delete theirs.
- Taking back an unconfirmed account, by signing in with a provider or by a reset link, now also removes two-factor, passkeys, linked accounts, other sessions and API tokens set up by whoever made it.
- Guests are never approved automatically as "returning commenters": the address they type proves nothing. Approval by history is for signed-in people, by account.
- A module can no longer widen the content security policy to every https host (`https://*`); only `host`, `host:port` and `*.domain.tld` are kept, and only switched-on modules' origins count.
- CSP reports store paths with secret tokens (reset, sign-in, preview and unsubscribe links) replaced by `{token}`, and analytics no longer counts or lists such paths.

### Changed

- Docker Compose passes `docker/compose.env` to the app containers, so module switches, backup encryption, Sentry and schedules set there take effect.
- `module:add`/`remove`/`preset` keep Cargo's `default-members` in step again (a formatter had spread the list over several lines), and removing a module works when its `module.json` can't be read.
- The scaffold's `inspire` command is gone.
- Saving a page keeps a module field's saved value when the form doesn't send that field (a form opened before the module added it), instead of clearing it.
- Rust keywords (`type`, `fn`, ...) are refused as module names by `make:module` and the module CLI, and `build.rs` matches a module's Cargo dependency by line instead of a text search.
- `module:remove` works while other modules are broken (made for another CMS version after a major upgrade, say) or after the module's folder was deleted; adding modules is still checked first.
- Only installed modules are built and tested: `module:add` and `module:remove` keep the workspace's `default-members` in step with `cms.modules.json`, so a removed module that no longer compiles doesn't break the build.
- The app refuses to start if a module's `Module::name()` differs from its folder's name or repeats another's, instead of quietly losing its settings and translations.
- Deleting an account, by its owner or by an admin under Admin → Users, now deletes what every installed module keeps about the person and their sessions on every device, in one transaction with the account. Admin deletions used to leave module data (comments, contact messages, a newsletter subscription) behind.
- Editing a role keeps permission keys this install doesn't know, such as a removed module's, so adding the module back restores the grants.
- The headless API is a module, `api`, installed by default: personal access tokens, `/api/me`, `/api/pages`, `/api/openapi.json` and `/api/docs`. `API_ENABLED=false` switches it off (`/api/version` stays). In the data export, API tokens moved from `api_tokens` to `modules.api`.
- The installable web app (manifest, icons, service worker, offline page) is a module, `web_app`, installed by default; `WEB_APP_ENABLED=false` makes the site a plain website. The site registers its worker only when the manifest is linked.
- Webhooks are a module, `webhooks`, installed by default; `WEBHOOKS_ENABLED=false` stops deliveries too. URLs, the table and the permission (`settings.manage`) are unchanged. Scheduled publishing emits a `PageWentLive` event, and the SSRF guard modules use moved from `support::webhooks` to `support::public_urls`.
- The contact form is a module, `contact`, installed by default, and the forms module requires it. Its permission is `contact.read` (was `messages.read`); a migration renames it in every role. In the data export, contact messages moved from `contact_messages` to `modules.contact`. **Upgrading:** a site whose `cms.modules.json` was set by hand runs `npm run module:add contact` to keep the form (the build says so if `forms` is installed without it).
- A module's `requires` now only needs the other module installed, not listed before it: migrations run in name order either way.
- Preview links are a module, `previews`, installed by default; `PREVIEWS_ENABLED=false` switches them off, links already shared included. URLs and the table are unchanged.
- The content calendar is a module, `calendar`, installed by default; `CALENDAR_ENABLED` switches it off. URLs are unchanged.
- Importing from WordPress and Markdown is a module, `import`, installed by default, with the redirects from imported content's old addresses. Its permission is `import.content` (was `content.import`); a migration renames it in every role, so grants carry over. `IMPORT_ENABLED` switches it off.
- Redirects and the 404 log are a module, `redirects`, installed by default. `redirects.manage` keeps its key and the URLs are unchanged; `REDIRECTS_ENABLED` switches it off, and old 404s are pruned by its own `redirects:prune` at the `cms:prune` time. Modules' web middleware now runs right after the site is resolved, where the 404 handling ran.
- The broken-link checker is a module, `link_checker`, installed by default. It still uses `pages.view`; `LINK_CHECKER_ENABLED` switches it off, `SCHEDULE_LINKS` keeps its name, and the overview's warning is the module's card.
- Page-view analytics are a module, `analytics`, installed by default. `analytics.view` keeps its key, and the "Count page views" switch moves from Settings to Settings → Analytics with each site's choice carried over. `ANALYTICS_ENABLED` switches the module off. Modules can now add web middleware (`Module::web_middleware`) and cards on the admin overview (`Module::dashboard`, shown by `resources/js/admin/DashboardCard.vue`).
- CSP violation reports are a module, `csp_reports`, installed by default. The `csp_reports.view` permission keeps its key, so roles keep their grants, and a new `CSP_REPORTS_ENABLED` setting turns it off. They're pruned by their own `csp-reports:prune`, scheduled at the same time as `cms:prune`. Without the module, the policy asks browsers for no reports.
- The repository is a Cargo workspace: the kernel (`cms-kernel`), one crate per module (`cms-module-<name>`), and the site (`app/`), which hands the kernel its modules at startup. Modules use the kernel as `cms_kernel::…`; `module:add` and `module:remove` keep the module dependencies in `Cargo.toml` in step with `cms.modules.json`. This is the first step towards a kernel with every feature a module (docs/module-plan.md, "Kernel and modules").

### Added

- `npm run setup` lists every module after the preset, with the preset's ticked: space ticks or unticks, `a` ticks all. `--modules a,b` and `npm run module:set a,b` choose an exact list.

- `npm run ci` runs CI on your machine: format, lint, tests, generated code, the dependency audit and the browser tests. Add `--full` for the scaffold and the module presets. GitHub Actions now runs only when started by hand.

- Deploy setups in `deploy/`: one server with automatic HTTPS (Compose plus Caddy, for EC2, Lightsail, Hetzner and the like), Railway, a Render Blueprint, and Fly.io. [docs/deployment.md](docs/deployment.md#choosing-a-host) compares them, with an ECS recipe for managed AWS.

- The `mcp` module: AI assistants (MCP clients) can work in the CMS as the person who connected them, through an MCP server at `/api/mcp`. Apps sign in with OAuth 2.1 (dynamic registration, PKCE, a consent screen), or with a personal token from Settings → AI assistants, and either may be read-only. The kernel offers tools for content, media, menus, people, settings, the audit log and system status, and modules add their own through the new `Module::tools` hook ([docs/ai-assistants.md](docs/ai-assistants.md), [docs/module-api.md](docs/module-api.md#ai-tools)).
- Saving content is one service (`support::editing`) shared by the page and entry editors and the AI tools.
- Audit entries recorded while an assistant works carry `"via"` in their properties.
- Content types: posts are kept with pages but have their own permissions (`posts.*`), screens under Admin → Content and a blog at `/blog` with a feed (see docs/content-types.md).
- Operations: encrypted off-site backups (`BACKUP_OFFSITE_DISK`, `BACKUP_ENCRYPTION_KEY`), a `/health` check, a heartbeat ping for dead man's switches (`HEARTBEAT_URL`) and error reporting to Sentry-compatible services (`SENTRY_DSN`).
- Modules can serve the home page (`Module::serves_home`).
- Every image size is made when an image is uploaded, and the media library shows where each image is used.
- [docs/module-api.md](docs/module-api.md): what modules may rely on through 1.x (stable), what may still move (provisional), and a guide to writing a module. [docs/upgrading.md](docs/upgrading.md) has a section on upgrading a 0.x checkout.
- `Module::api_routes`, modules' entries in the site's account settings (`resources/js/site/settings-nav.ts`), and a `PasswordChanged` event for any change of password (by the user, a reset link or an admin).
- `Module::head`: fixed tags a module adds to the `<head>` of every site or admin page.
- `Module::personal_data` and `Module::forget`: modules add what they keep about a person to their data export and delete it with their account. Comments and newsletter subscriptions now do both (they were missing from the export and stayed after an account was deleted).
- `npm run setup`: sets a site up from a preset (`minimal`, `blog`, `site` or `everything`): a `.env` with a fresh key if there's none, the preset's modules and the migrations. `npm run module:preset <name>` switches an existing site.
- Module manifests can declare `requires` and `conflicts`. `module:add` adds what a module requires first, `module:remove` refuses while another module requires it, and both builds check the same rules.
- `Module::editor_panel`: a module can add a panel to the page and entry editors, rendered by its `resources/js/admin/EditorPanel.vue`.
- Separate site and admin services on Laravel for Rust: a shadcn-vue site with server rendering, and a Nuxt UI admin.
- Pages in Markdown with translations, revisions, approval of changes to live pages, a trash, scheduled publishing, nesting, and blocks (hero, call to action, gallery).
- Tags with tag pages, Atom feeds for the site and each tag, a sitemap, JSON-LD, and redirects for renamed pages.
- Media with responsive images, and document downloads.
- Menus, site search, a contact form, self-hosted fonts, and live updates over WebSockets.
- Accounts: email verification, TOTP two-factor authentication, passkeys, one-time email sign-in links, Google/GitHub/Microsoft sign-in, breached-password checks, "Your data" export and account deletion.
- Staff tools: roles and permissions, an audit log, impersonation with a time limit, backups with `backup:restore`, and the version on Admin → System.
- Outgoing webhooks: signed JSON for every page created, updated, deleted or going live, queued with retries, only to public `https://` addresses.
- Optional Cloudflare Turnstile on sign-up and the contact form.
- Third-party scripts (analytics, marketing) that load only after a visitor agrees in a consent banner, with anonymous consent records.
- An `<Icon>` component that inlines Iconify icons (Lucide, plus your own SVGs in `resources/icons`) at build time, so pages ship only the icons they use.
- Images in AVIF with sizes made on demand (`/img/...`), served through `<picture>` and the `<Image>` component.
- Generated Open Graph images for pages and the site (`/og/...`) for link previews.
- A content calendar (Admin → Calendar): scheduled and recently published pages and entries in a month or week view, filtered by type, with drag-and-drop rescheduling for publishers.
- Shareable preview links: a link to a page's or post's draft that anyone can open without an account, lasting 1, 7 or 30 days, listed on the form and revocable, never cached or indexed.
- Per-page search and sharing settings: a search title, meta description, share image from the media library and "Hide from search engines" (noindex, and left out of the sitemap), each falling back to the title, excerpt and generated card.
- Modules: optional features in `modules/<name>/` (Rust, Vue pages, admin sidebar entries, translations, migrations, tests), switched on and off with `npm run module:add` and `module:remove`. The examples are the first.
- Module permissions and settings: a module adds permissions to the roles editor (grouped under its name) and settings staff edit under Admin → Settings, declared in Rust and checked on save. The examples show both.
- Module checks: a module reports problems in its configuration (`Module::checks`), shown in the startup logs, by `doctor` (an error fails it) and on Admin → System.
- Admin → Modules: every installed module with its description, version, CMS compatibility, whether it's on (and its env variable), its checks, permissions, tables and a link to its settings. Read-only, for staff with `system.manage`.
- Generators for people and AI agents: `npm run make:module`, `make:page`, `make:resource`, `make:model` and `make:migration` write working, tested code, list every file they touch, refuse to overwrite, and take `--dry-run`. `--module=<name>` puts resources, models and migrations inside a module. `npm run make` lists them; the `cms-generators` skill tells agents when to use which.
- Module content hooks: modules add blocks to page bodies (sanitized like the core's) and extra fields to pages (in a section of the page form, stored per page).
- A form builder (the `forms` module): staff with `forms.manage` build forms under Admin → Forms, editors put them on pages with a `form` block, and submissions are checked against the fields, kept in the inbox with their answers and emailed to the form's addresses.
- A newsletter (the `newsletter` module): double opt-in sign-up at `/newsletter` or from a `newsletter` block, a consent record per subscriber, one-click unsubscribe (`List-Unsubscribe`), campaigns in Markdown with a preview and a test send, sent per language in rate-limited batches on the queue with sent, failed and unsubscribed counts and no tracking, and CSV import and export behind `newsletter.export`.
- Comments (the `comments` module): under posts (and pages, or per page), with replies one level deep, from guests or signed-in people as the settings allow, in a small Markdown subset with `rel="nofollow ugc"` links. A moderation queue under Admin → Comments with email to moderators, auto-approval of returning commenters, spam memory, the honeypot, Turnstile and a rate limit, and live updates of approved comments.
- Module page sections: `Module::page_section` gives a module a section under every live page on the site, rendered by its `PageSection.vue`.
- The site installs as an app (manifest and generated icons), and a service worker shows an offline page when the network is gone.
- OpenTelemetry tracing over OTLP, off until an endpoint is set.
- Docker Compose deployment with Postgres, Redis (password required), a queue worker, the scheduler, SSR and Reverb.
- Feature tests for every business rule, and browser tests with Playwright.
- Image providers: `IMAGE_PROVIDER` hands resizing to imgproxy (signed URLs) or Cloudflare instead of this server; `<Image>` takes `sources` the server builds.
- An icon for menu links, chosen with the admin's icon picker from `src/support/content_icons.json`.
- Redirects and a 404 log: staff add `301`/`302` redirects (checked against loops, chains and system paths, with hit counts) and turn logged 404s into redirects; renamed pages' automatic redirects are shown beside them. A new `redirects.manage` permission.
- A broken-link checker: links in published pages are checked daily or on demand (other sites politely, never private addresses), listed under Admin → Broken links with the pages to fix, and counted on the overview.
- Page-view analytics on the admin overview (views, daily visitors, top pages and referrers), counted on the server without cookies, scripts or stored personal data, behind the `analytics.view` permission and a switch in Settings → Analytics.
- A command palette in the admin (Ctrl+K / ⌘K) for screens, pages and common actions; a warning before leaving unsaved edits; multi-file drag-and-drop uploads; and *Duplicate* for pages.
- Focal points and crops for media-library images, set under *Framing* in Media: the focal point is `object-position` and provider gravity, the crop applies to every resized copy without touching the upload.
- A WebP fallback after AVIF for `<Image>` and Markdown images, blurred placeholders shown until an image loads (`media:placeholders` fills them in for existing media), and named image presets (`<Image preset="hero">`) defined once in `resources/js/shared/image-presets.json`.
- Media folders (nested; create, rename, move, delete when empty or by moving the contents up), moving files singly or in bulk by ticking or dragging, captions, search by name, alt text and caption, filters for type, shape, size, date and unused files, sorting, and where each file is used. The folder and filters are in the URL, and the media picker in forms has the same folders and search.
- Content-Security-Policy violation reports: the policy reports to `/csp-reports` (`report-to` and `report-uri`). Reports are counted per directive, blocked origin and page, without IP addresses, and listed under Admin → CSP reports for roles with the new `csp_reports.view` permission. `csp-reports:prune` deletes those not seen for 30 days.
- Multi-site foundation: several sites by host name from one installation, with their own pages, menus and settings, and an admin site switcher (docs/multi-site.md).
- Editing locks: one editor at a time per page or entry, with "Take over", locks that lapse when the editor leaves or goes idle, and saves refused when the page changed since it was opened.
- Importing from WordPress (a WXR export) and Markdown files with front matter: pages, posts, dates, parents, tags, authors, featured and inline images, and redirects from the old addresses. A dry-run summary first, then a queued run with progress under Admin → Import (new `import.content` permission), or `import:wordpress` / `import:markdown` on the server. Safe to re-run. See docs/importing.md.

- Content checks before publishing: a Checks panel in the page and entry editors lists missing alt text, skipped headings, vague or empty links, search titles and descriptions that don't fit, long paragraphs, a missing share image and links to missing or unpublished pages, each with a severity and a fix hint. Publishing with errors asks first, or is refused when Admin → Settings says so (imports then keep such items as drafts). Modules add rules with `content_checks()`.

### Upgrade notes

For installs running an earlier checkout of `main`:

- The Docker image has no entrypoint any more: commands are whole, as in `docker compose run --rm admin app user:create-admin` or a start command of `app queue:work`. Add `app` in front of commands you pass to the image. The SSR image is built from `docker/ssr.Dockerfile` instead of the `ssr` stage.

- If you build your own Docker image, its server stage now also copies `app/`, `crates/`, `modules/` and `.cargo/` (the site, kernel and module crates of the workspace), as the bundled Dockerfile does.
- Docker Compose passes everything in `docker/compose.env` to the app containers. Settings you added there before (module switches, `BACKUP_ENCRYPTION_KEY`, `SENTRY_DSN`) were ignored until now, so check them before you upgrade.
- Run `migrate --force` (Compose's `migrate` service does) for the new tables.
- Docker Compose: add `REDIS_PASSWORD` to `docker/compose.env` before `docker compose up`, or point `REDIS_URL` at a managed Redis.
- The Docker image now installs fonts (Inter, IPA Gothic) for Open Graph images; if you build your own image, install fonts for the languages you publish in.
- The example pages moved to `modules/examples`, and their routes are now named `examples.*` (such as `examples.admin.index`). `EXAMPLES_ENABLED` works as before. If you changed the examples, move your changes there. If you build your own Docker image, copy `modules/` and `cms.modules.json` into each stage, as the bundled Dockerfile does.
- `<Image>` now takes `sources` (from `media.sources(max)` on the server) instead of `media` and `max`. If you build your own Docker image, copy `src/support/content_icons.json` into the assets stage, as the bundled Dockerfile does.
- Run `media:placeholders` once to give existing images their blurred placeholder. If you build your own Docker image, copy `resources/js/shared/image-presets.json` into the server stage, as the bundled Dockerfile does.
- Passkeys need `APP_URL` to use a domain name (such as `localhost` or `example.com`), not an IP address.
- Docker Compose now runs PostgreSQL 19 (was 17), with its volume mounted at `/var/lib/postgresql` as the image expects from version 18. Postgres can't open an older major version's data directory, so before upgrading, dump the database (`docker compose exec db pg_dump -U cms -Fc cms > cms.dump`), remove the `db-data` volume, start the new version and restore the dump with `pg_restore`. A managed database is unaffected; the image's `pg_dump` is now version 19 and also backs up older servers.

[Unreleased]: https://github.com/Trinity-GK/crustalis/compare/v1.7.0...main
[1.7.0]: https://github.com/Trinity-GK/crustalis/compare/v1.6.0...v1.7.0
[1.6.0]: https://github.com/Trinity-GK/crustalis/compare/v1.5.0...v1.6.0
[1.5.0]: https://github.com/Trinity-GK/crustalis/compare/v1.4.0...v1.5.0
[1.4.0]: https://github.com/Trinity-GK/crustalis/compare/v1.3.0...v1.4.0
[1.3.0]: https://github.com/Trinity-GK/crustalis/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/Trinity-GK/crustalis/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/Trinity-GK/crustalis/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/Trinity-GK/crustalis/releases/tag/v1.0.0
