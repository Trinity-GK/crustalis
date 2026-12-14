# Roadmap

What the next releases are meant to contain. Versions follow [Semantic Versioning](upgrading.md#versions):
minor releases add features and keep the stable [module API](module-api.md); anything that breaks it
waits for 2.0. The order below is the plan, not a promise of dates, and a release may grow or shrink
as work lands. The design notes behind 1.0 are in [The module plan](module-plan.md).

| Version | Theme | Status |
| --- | --- | --- |
| [1.1](#11-notifications-and-faster-images) | Notifications and faster images | Released (`v1.1.0`) |
| [1.2](#12-multi-site-finished) | Multi-site, finished | Released (`v1.2.0`) |
| [1.3](#13-editorial-workflow) | Editorial workflow | Released (`v1.3.0`) |
| [1.4](#14-provisional-features-become-modules) | Provisional features become modules | Released (`v1.4.0`) |
| [1.5](#15-ecosystem) | Ecosystem | Released (`v1.5.0`) |
| [1.6](#16-content-modelling-and-declarative-plugins) | Content modelling and declarative plugins | Released (`v1.6.0`) |
| [1.7](#17-webassembly-plugins) | WebAssembly plugins | Released (`v1.7.0`) |
| [1.8](#18-email) | Email | Released (`v1.8.0`) |
| [1.9](#19-the-visual-editor) | The visual editor | Released (`v1.9.0`) |
| [1.10](#110-update-notices-and-admin-flows) | Update notices and admin flows | Released (`v1.10.0`) |
| [2.0](#20-everything-is-a-module) | Everything is a module | Released (`v2.0.0`) |

Every release also takes in dependency updates and security fixes as they come, and ships with
Japanese translations for every new string.

## 1.1: notifications and faster images

Released in `v1.1.0` ([CHANGELOG](../CHANGELOG.md)). In short:

- **Notifications:** a live bell in the admin, email, and each person's choices per kind
  ([Notifications](notifications.md)), with the `notices` module hooks.
- **Images:** `IMAGE_FORMATS` (WebP by default instead of AVIF), resized copies made on first request
  instead of at upload, and lossy WebP.
- **Modules:** feeds became a module; modules from other repositories (`module:add github:…`); the
  `HeaderItem.vue` top-bar convention.
- **Tooling:** `npm run cms:update`, `npm run images:push`, the pre-push checks, and a feature guide
  in `docs/features/`.
- **Fixes:** translation saves respect the editing lock and refuse stale versions.

**To release:** move the Unreleased entries into `## [1.1.0]`, bump `version` in `Cargo.toml` and tag
`v1.1.0` ([Making a release](upgrading.md#making-a-release-maintainers)).

## 1.2: multi-site, finished

Today host resolution, per-site pages, menus, settings and caches, and the admin site switcher work;
the rest is listed under [Status in Multi-site](multi-site.md#status). This release finishes it, in
this order:

1. **Roles per site** (done): a role for one site replaces someone's role everywhere else, and the
   switcher lists each person's own sites. Existing roles keep applying everywhere, so upgrading
   needs no data migration.
2. **Per-site slugs** (done): `/about` can exist on every site, and so can a translation's slug or an
   old address.
3. **Media per site** (done), with a shared library option.
4. **`site_id` on everything else** (done): third-party scripts, redirects and the 404 log, forms,
   contact messages, tags, the audit log, CSP reports, webhooks, analytics and the newsletter, and
   revisions and changes named by ID.
5. **Scheduled tasks per site** (done): publishing, `cms:prune` and the link checker loop over the
   sites; site search filters by site. OG images and the content cache were already keyed by site.
6. **Languages per site** (done): each site offers some of the app's languages, with its own default.
7. **Sites in the admin** (done): admins create and edit sites, their host names, languages and media
   sharing under System › Sites.

**Done when:** two sites on one installation have their own editors, slugs, media and languages, and
`modules/pages/tests/multi_site.rs` proves no screen or ID reaches across.

## 1.3: editorial workflow

Small features that make working together smoother, most of them building on notifications:

- **More notices** (done): proposers hear when their change is approved or turned down; authors hear about
  comments on their own posts; a daily digest email for people who'd rather not get one email each.
- **More channels** (done): Slack, Microsoft Teams or any webhook as a notification channel, chosen per
  kind like email.
- **Translations** (done): revisions of their own (today only the original page keeps them), and catching
  two people creating the *first* translation in a language at the same moment.
- **Passkeys count as two-factor** (done) for staff when `REQUIRE_STAFF_2FA` is on, so an authenticator app
  becomes optional for people with a passkey.
- **Content types from modules** (done): a hook to add a content type and its sidebar entry, instead of
  editing `AdminLayout.vue`.

## 1.4: provisional features become modules

The features [module-api.md](module-api.md#provisional) lists as provisional move out of the kernel,
one pull request each, the way the feeds did in 1.1. Each is **installed by default**, so an
upgrading site keeps it, and each move keeps its migrations, permission keys and settings:

- OG images (done: the og_images module). SEO tags, the sitemap and `robots.txt` stay in the kernel:
  every public page and module uses `seo::describe`, so a site without them isn't a site
- Search (done)
- Menus (done)
- Third-party scripts and consent (done)
- Social login (done) and magic links (done). Passkeys stay in the kernel: they count as the staff
  second factor (`User::owes_two_factor`), which modules shouldn't be able to remove
- Fonts (done) and content icons (done: the menus module's)
- Image providers, gaining imgix and Bunny Optimizer alongside local, imgproxy and Cloudflare (done: the image_providers module)

**Done when:** each can be removed with `npm run module:remove` and the kernel still builds and passes
its tests, and the provisional list in [module-api.md](module-api.md) is empty apart from what 2.0
moves.

## 1.5: ecosystem

- **A registry with modules in it:** `modules.registry.json` is empty today, so `npm run module:search`
  finds nothing. Publish the first modules from their own repositories and list them.
- **Compatibility checks:** each listed module is built and tested against every CMS release.
- **Docs per module**, generated from its manifest and config section.

## 1.6: content modelling and declarative plugins

Every CMS this one is compared with lets editors shape their content (custom fields, ACF, blueprints,
the content-type builder), and that's also most of what WordPress sites install plugins for.

- **Field types:** long text, rich text, number, yes/no, choice, media (one or many), a reference to
  another page, post or type, link, colour, and repeatable groups, alongside today's text and date.
  Fields are kept in revisions, approvals and translations. *Done.*
- **Types and globals defined in the admin** (Admin → Content model), per site, with a single-item
  type for things like the footer text or company details. *Done.*
- **Declarative plugins** ([design](plugins.md)): a signed package that adds settings, permissions,
  page fields, template blocks, sidebar links, translations and CSP origins, installed from
  Admin → Plugins without a rebuild and loaded by every server. *Done* ([guide](features/plugins.md)),
  except page fields, which move to 1.7.

**Done when:** an editor can add a type with fields and a global in the admin, and a plugin uploaded
in the admin adds a setting and a block on every server without a restart.

## 1.7: WebAssembly plugins

Plugins with code, sandboxed in WebAssembly ([design](plugins.md)): a versioned interface
(`cms:plugin@1.0.0`), a Rust SDK and template, blocks, content checks, page sections, events,
schedules, routes under `/plugins/{id}/`, MCP tools, admin screens described as JSON, and data kept in
records the CMS can export and delete. Each plugin gets only the access the admin approved, a time and
memory budget per call, and fails without breaking the page.

- **Done:** the interface (`cms:plugin@1.0.0`), Wasmtime with a fuel, time and memory budget per call,
  the Rust SDK and an example, blocks, content checks, routes, AI tools, hourly and daily runs, records,
  reading content and HTTPS requests to declared hosts, each approved in the admin
  ([guide](features/plugins.md#plugins-with-code)); admin screens and overview cards described as JSON
  and drawn by the admin ([admin screens](features/plugins.md#admin-screens)); page events from the
  queue ([events](features/plugins.md#events)); records about a person, in their data export and
  deleted with their account ([records about people](features/plugins.md#records-about-people));
  sections under live pages ([page sections](features/plugins.md#page-sections)); page fields
  ([page fields](features/plugins.md#page-fields)); writing drafts through the editing rules, never
  publishing ([writing content](features/plugins.md#writing-content)); a template,
  `npm run make:plugin`, that packs and installs as it is.

**Done when:** a third-party plugin built from the template is installed from a file, asks for and
gets its capabilities, and its block, admin screen and scheduled job work on every server.

## 1.8: Email

Email templates in MJML, campaigns and automated email, in the `email` and `newsletter` modules and
a first-party plugin ([plan](plans/email-plugins.md)).

- **Done:** the `email` module: MJML templates compiled by `mrml` or the MJML API, versions per
  language, a sandboxed preview, test sends, the email style, one sending path with its rate, the
  send log, suppressions, unsubscribe pages and bounce handling with signed provider webhooks
  ([guide](features/email.md)); the sender domain check
  ([email delivery](features/email-delivery.md#sender-domain)); campaigns on templates, with tags,
  saved audiences, scheduling, pausing, safety stops, tracking choices, full MJML, and campaigns kept
  as templates; the member opt-in on the sign-up form and profile ([newsletter](features/newsletter.md));
  the account emails on editable templates; events about people for plugins, with person tokens and
  the `people` capability ([events](features/plugins.md#events-about-people)); `cms:plugin@1.1.0`,
  where plugins send template email within limits the admin sets and run again later
  ([sending email](features/plugins.md#sending-email)); and the `auto-email` plugin, whose rules
  send a template when something happens, now or later
  ([automated email](features/plugins.md#automated-email)).

**Done when:** an admin installs `auto-email` from a file and sets up "contact form → thank-you now"
and "post went live → subscribers in its language after 30 minutes", and both arrive once.

## 1.9: the visual editor

Editing pages without writing Markdown, over the same Markdown.

- **Done:** a visual body editor (Nuxt UI's TipTap editor) beside the Markdown editor, writing the
  same Markdown, with blocks as cards edited in forms each block declares (`Module::block_types`;
  a plugin's from its example), and a check that keeps a body it would change (a table, raw HTML)
  in Markdown ([markdown and blocks](features/markdown-and-blocks.md)).
- **Later:** a slash menu and drag handles for blocks, and tables (the side-by-side live preview
  is in the ideas below).

## 1.10: update notices and admin flows

Released in `v1.10.0` ([CHANGELOG](../CHANGELOG.md)):

- **Update notices:** a daily check for a newer CMS release, shown on Admin → System and the
  overview, with a notice to staff who manage the system ([Versions and upgrading](upgrading.md#knowing-when-theres-a-release)).
- **Admin flows**, from a review of every admin screen: no lost work on password confirmation,
  new items open in their editor, and clearer content, people, settings and email screens.
- **Passkeys become a module**, the first step of [2.0](plans/everything-a-module.md).

## Ideas, by value

Not scheduled yet, highest value first. Each is a module unless noted:

1. **Video and embeds:** oEmbed resolved when saved, shown as a click-to-load thumbnail, with
   `frame-src` only for the providers the admin turns on, and the consent module's say.
2. **A write API for headless sites:** token scopes, create, update and publish through the same
   editing rules as the admin, filtering, uploads, and preview for an external frontend.
3. **AI help in the editor**, with your own provider: alt text, search titles and descriptions,
   translation drafts, summaries, all as suggestions.
4. **Content releases:** group changes to many pages and menus, preview them together, and publish
   them at once or at a time.
5. **Side-by-side live preview** with click-to-edit (kernel).
6. **Memberships:** members-only and paid pages with Stripe Checkout, and member-only newsletters.
7. **Review stages** beyond approve or reject, for every content type.
8. **Media:** video and audio with poster frames, and sanitized SVG.

## 2.0: everything is a module

The last step of the [kernel and modules plan](module-plan.md#kernel-and-modules-everything-optional):
pages, media, accounts and the admin shell become modules, so the kernel is the framework layer and a
headless or API-only site installs only what it needs.

Because every module builds on those, this changes the module API. 2.0 collects the breaking changes
that wait for it, with an upgrade guide and data migrations, so a 1.x site upgrades in place.

The steps, in order, are in [the 2.0 plan](plans/everything-a-module.md): first the provisional
features (passkeys, the sitemap and structured data, the core's content checks) in 1.x releases, then
the split of the `Module` trait, pages, media, account flows and the admin shell.

Released in `v2.0.0` ([CHANGELOG](../CHANGELOG.md)):

- **Every feature is a module:** pages, media, accounts and the admin panel left the kernel, with
  hooks (`PageHooks`, `MediaHooks`) for what modules add to them.
- **Presets for every kind of site:** `minimal` (the kernel alone), `headless` (pages, media and the
  API), `blog` and `site`; CI builds each and tests the ones without the admin.
- **Upgrading in place:** `cms:update` adds the modules of features that left the kernel, and
  [the guide](upgrading.md#upgrading-a-1x-site-to-20) maps every moved import.
- **New modules:** the [response cache](features/response-cache.md), co-editing, feedback and polls,
  accessibility, text messages, bookings and QR codes.

## After 2.0: building blocks

General modules for sites where members post, talk, review and pay, each useful on its own: profiles,
reports, member submissions, private conversations, reviews, saved searches, search facets, payments
to the site and memberships ([plan](plans/building-blocks.md)). The API learns to write, with scopes,
OAuth apps and integrations, configured in Admin → Settings → API and off until staff turn it on
([plan](plans/api-writes.md)). Holding money for others, payouts and orders stay out: a site that
needs them builds that module itself.

Then our own versions of the most popular Laravel, Nuxt and Next.js add-ons we don't have yet
([plan](plans/popular-modules.md)), in this order:

1. insights (monitoring, errors, logs): done, [Insights](features/insights.md)
2. an AI writing assistant: done, [AI writing assistant](features/ai.md) (alt text, translations and a content check to follow)
3. feature flags with A/B tests: done, [Feature flags](features/feature-flags.md)
4. exports to CSV and Excel: done, [Exports](features/exports.md) (pages, entries and the queue to follow)
5. events with calendar feeds: done, [Events](features/events.md) (map locations with `maps`)
6. maps: done, [Maps](features/maps.md) (Google Maps and Mapbox styles to follow)
7. phone, money, address and opening-hours fields: done, [Content types](features/content-types.md#phone-numbers-money-addresses-and-opening-hours)
8. browser push: done, [Browser notifications](features/web-push.md)
9. countries, goals and Web Vitals in analytics: done, [Analytics](features/analytics.md)
10. PDFs: done, [PDF](features/pdf.md) (receipts and tickets from other modules to follow)
11. QR codes: done, [QR codes](features/qr-codes.md)
12. bookings: done, [Bookings](features/bookings.md) (payment and two-way calendar sync to follow)
13. SMS: done, [Text messages](features/sms.md)
14. an accessibility check: done, [Accessibility](features/accessibility.md)
15. polls and feedback: done, [Feedback and polls](features/feedback.md)
16. co-editing: done, [Co-editing](features/co-editing.md) (translations and content model entries to follow)

- **Done:** Meilisearch in one step (`search:setup`, the Compose profile, the configuration checks).
- **Done:** the routes module: languages in addresses (`/en/`, `/jp/`), the interface following the address, slug rules per site, and tidying mistyped addresses ([Addresses](features/addresses.md)).
- **Next for addresses:** slugs in the title's own script (`/ja/pages/会社概要`), address patterns per type (`/blog/{year}/{slug}`), pages at the root (`/about`), translated type prefixes (`/ja/ブログ/…`), a home page per language (`/ja`), and a language per domain on multi-site installations.

## Not planned

- **CI on GitHub for every pull request.** CI runs on the maintainer's machine (`npm run ci`, `--full` before a release); the GitHub workflow stays for starting by hand.
- **Separate databases per customer** (multi-tenancy in Loco's sense). Multi-site shares one database.
- **Static site generation.** Pages are rendered on the server and cached, which keeps editing instant.
