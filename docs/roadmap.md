# Roadmap

What the next releases are meant to contain. Versions follow [Semantic Versioning](upgrading.md#versions):
minor releases add features and keep the stable [module API](module-api.md); anything that breaks it
waits for the next major release, 3.0. The order below is the plan, not a promise of dates, and a release may grow or shrink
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
| [2.1](#21-an-api-that-can-write) | An API that can write | Released (`v2.1.0`) |
| [2.2](#22-a-sitemap-of-every-page) | A sitemap of every page | Released (`v2.2.0`, `v2.2.1`) |
| [2.3](#23-members-profiles-reports-and-submissions) | Members: profiles, reports and submissions | Released (`v2.3.0`, `v2.3.1`, `v2.3.2`) |
| [2.4](#24-open-source-and-a-stable-release) | Open source and a stable release | Released (`v2.4.0`) |
| [2.5](#25-click-paths) | Click paths | Released (`v2.5.0`) |
| [2.6](#26-members-talk-conversations-reviews-and-saved-searches) | Members talk: conversations, reviews and saved searches | Next |
| [2.7](#27-payments-and-memberships) | Payments and memberships | Planned |
| [2.8](#28-editorial-releases-review-stages-and-live-preview) | Editorial: releases, review stages and live preview | Planned |
| [3.0](#30-a-stable-module-api) | A stable module API | After 2.x, not scheduled |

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

## 2.x: features, without breaking anything

The 2.x releases add modules and features and keep the [module API](module-api.md) as 2.0 left it,
so a 2.0 site takes each one in with `npm run cms:update`. Most of the work is general modules for
sites where members post, talk, review and pay, each useful on its own
([building blocks](plans/building-blocks.md)). Holding money for others, payouts and orders stay
out: a site that needs them builds that module itself.

### 2.1: an API that can write

The API learns to write, through the same editing rules as the admin, configured in
Admin → Settings → API and off until staff turn it on ([plan](plans/api-writes.md)). It comes first
because it needs none of the other blocks and is useful alone: scripts that publish content, imports
from another system, editorial and mobile apps, and headless sites with their own frontend.

- Scopes on tokens, the settings screen, problem-details errors, and tokens bound to their site.
- Content writes over the tools the MCP server already shares, with `If-Match` and idempotency keys.
- Media uploads and comment moderation.
- OAuth apps staff register (the OAuth server moves from the mcp module into its own `oauth` module), and integrations
  with service accounts.

Released in `v2.1.0` ([CHANGELOG](../CHANGELOG.md)):

- **Writing, off until staff turn it on:** scopes per resource and action, the roles that may write,
  token lifetimes and tokens bound to their site, under Admin → Settings → API.
- **Content, media and comments** through `/api/v1`, over the same tools as the admin and the AI
  assistant, with `If-Match` versions, idempotency keys and problem-details errors.
- **Apps and integrations:** the OAuth server is its own `oauth` module; staff register apps that
  sign people in, and make integrations for servers, each a service account with a role.
- **Guard rails:** the websites that may write from a browser, write limits per token and per site,
  and the latest writes from the audit log.

### 2.2: a sitemap of every page

Released in `v2.2.0` ([CHANGELOG](../CHANGELOG.md)), ahead of the member releases, so sites whose
pages come from modules get a full sitemap now:

- **The sitemap module:** `/sitemap.xml` from every module's public pages, through the kernel's new
  `Module::public_pages` hook, and Admin → Settings → Sitemap to leave pages and groups out and add
  addresses ([Sitemap](features/sitemap.md)). It takes `/sitemap.xml` over from the seo module.
- **Deploys refresh cached content** at once, as the response cache's pages already did.

### 2.3: members: profiles, reports and submissions

Released in `v2.3.0`, with fixes in `v2.3.1` and `v2.3.2` ([CHANGELOG](../CHANGELOG.md)).

- **`reports`:** one queue for everything members flag, so every block after it has a moderation path.
  Done: comments are reportable ([Reports](features/reports.md)).
- **`profiles`:** public member pages, opt-in. Done: a handle, picture, bio and links at
  `/people/{handle}`, with the member's latest comments ([Profiles](features/profiles.md)).
- **`submissions`:** members post entries of a content type, with limits, sanitized Markdown, media
  checks and review before they go live. Done: staff open types under Admin → Submissions, members
  write at `/submissions` ([Submissions](features/submissions.md)).

### 2.4: open source and a stable release

Released in `v2.4.0` ([CHANGELOG](../CHANGELOG.md)): the MIT License, Laravel for Rust 0.3, stable
releases and release candidates ([Versions and upgrading](upgrading.md#stable-releases-and-release-candidates)),
update alerts that say what an update changes for the site, a backup and restore drill, a load test,
and checks on every pull request.

### 2.5: click paths

Released in `v2.5.0` ([CHANGELOG](../CHANGELOG.md)): the `clicks` module, each visitor's pages and
clicks that day under Admin → Clicks, without cookies or anything that identifies them
([Click paths](features/clicks.md)).

### 2.6: members talk: conversations, reviews and saved searches

- **`conversations`:** private messages, seen only by the people in them (staff only through a report).
- **`reviews`:** ratings on anything a module registers, such as entries or profiles.
- **`saved`:** favorites and saved searches with notices for new matches, and **search facets**.
- **Trust signals:** a verified phone number or staff verification as badges, and limits for new
  accounts the other blocks read.

### 2.7: payments and memberships

- **`payments`:** taking a payment to the site with Stripe, for any module that charges for something.
  Bookings and events use it first (the payment [bookings](features/bookings.md) left for later), and
  PDF receipts and tickets come with it.
- **`memberships`:** free or paid tiers, members-only pages, and member-only newsletters.

### 2.8: editorial: releases, review stages and live preview

- **Content releases:** group changes to many pages and menus, preview them together, and publish
  them at once or at a set time.
- **Review stages** beyond approve or reject, for every content type.
- **Side-by-side live preview** with click-to-edit.
- **Video and embeds:** oEmbed resolved when saved, shown as a click-to-load thumbnail, with
  `frame-src` only for the providers the admin turns on, and the consent module's say. The media
  library takes video and audio with poster frames, and sanitized SVG.

### Along the way

What the 2.0 modules left for later, taken in whichever 2.x release has room:

- Co-editing for translations and content model entries.
- Two-way calendar sync for bookings.
- The AI assistant's alt text, translation drafts and content check.
- Exports of pages, entries and the queue.
- Google Maps and Mapbox styles for maps.
- The visual editor's slash menu, drag handles for blocks, and tables.
- Addresses that keep every existing URL: slugs in the title's own script (`/ja/pages/会社概要`), a
  home page per language (`/ja`), and a language per domain on multi-site installations.

## 3.0: a stable module API

3.0 is for the breaking changes 2.x can't make, collected the way 2.0 collected its own: with an
upgrade guide, data migrations where they're needed, and `cms:update` doing what it can. It isn't
scheduled: it waits until a few 2.x releases show which provisional APIs hold up.

- **The provisional API becomes stable or goes:** `support::seo`, the content-check helpers, the page
  models besides `Page`, and `modules::routing()` ([module API](module-api.md#provisional)).
- **A smaller `Module` trait:** 2.6 moved the account, mail, text, dashboard and seeding hooks into
  the kernel's extension traits ([`AccountHooks` and the others](modules.md#the-kernels-extension-traits))
  and deprecated them on `Module`; 3.0 removes the deprecated methods. Traits whose only caller is a
  module may move into that module then, as `PageHooks` and `MediaHooks` already did.
- **`routes` gets a context**, with the configuration and the switched-on modules, in place of
  `modules::routing()`.
- **What 2.0 and 2.x deprecated is removed**, such as the `Permission::PagesView` constants.
- **Addresses that move URLs**, with redirects from the old ones: pages at the root (`/about`),
  patterns per type (`/blog/{year}/{slug}`), and translated type prefixes (`/ja/ブログ/…`).
- **A Laravel for Rust upgrade**, if the framework's next release breaks its own API.

## Popular add-ons (done)

Our own versions of the most popular Laravel, Nuxt and Next.js add-ons we didn't have
([plan](plans/popular-modules.md)), released by 2.0, in the order they were built:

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
- **Done:** the routes module: languages in addresses (`/en/`, `/jp/`), the interface following the address, slug rules per site, and tidying mistyped addresses ([Addresses](features/addresses.md)). What's next for addresses is under [2.x](#along-the-way) and [3.0](#30-a-stable-module-api).

## Not planned

- **All of CI on GitHub for every pull request.** Pull requests run the fast part (formatting, lint, the Rust tests and frontend checks their changes need, and the audit when dependencies change); the browser tests, presets, scaffold and other UI kits run on the maintainer's machine (`npm run ci`, `--full` before a release) or by hand on GitHub.
- **Separate databases per customer** (multi-tenancy in Loco's sense). Multi-site shares one database.
- **Static site generation.** Pages are rendered on the server and cached, which keeps editing instant.
