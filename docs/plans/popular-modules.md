# Plan: our own versions of the most popular framework modules

Status: proposed. The modules below come after the [2.0 split](everything-a-module.md). Most of them need only the kernel or the pages module, so they can start as soon as 2.0 is out, in the order below. Each one is installable alone and can be removed with `npm run module:remove`.

## How the list was made

The list started from what Laravel, Nuxt and Next.js sites install most. Popularity is monthly downloads in December 2026:

- **Laravel:** from Packagist.
- **Nuxt and Next.js:** from npm, where the npm API answered. Otherwise from the official [Nuxt module directory](https://nuxt.com/modules) and the usual Next.js lists.

Developer tools (linters, debug bars, test runners) and plain libraries with no feature of their own (HTTP clients, date libraries, drag and drop) were left out. What was left was grouped by feature, so Stripe, Cashier, Polar and Lemon Squeezy are one row, "payments". That gives the 50 rows below.

Status in the table:

| Mark | Meaning |
| --- | --- |
| ✅ | We have it. |
| 🟡 | We have part of it. |
| 📋 | Another plan covers it. |
| 🆕 | This plan adds it. |

| # | Feature | The popular packages (monthly downloads) | Here |
| --- | --- | --- | --- |
| 1 | AI in the app | `@ai-sdk/react` 58.6M, `laravel/ai` 4.4M, `openai-php/laravel` 1.2M, `prism-php/prism` 0.95M | ✅ [ai](../features/ai.md) (alt text, translations and a content check to follow) |
| 2 | Email templates | `@react-email/components` 47.3M | ✅ email module |
| 3 | Rich text editor | `@lexical/react` 36.2M | ✅ Markdown and the visual editor |
| 4 | Maps | `@googlemaps/js-api-loader` 35.7M, `@nuxtjs/leaflet` 68k | ✅ [maps](../features/maps.md) |
| 5 | Spreadsheets | `phpoffice/phpspreadsheet` 19.2M, `league/csv` 13.1M, `maatwebsite/excel` 8.2M | ✅ [exports](../features/exports.md) (pages, entries and large exports to follow); 🟡 import |
| 6 | QR codes | `bacon/bacon-qr-code` 20.2M, `endroid/qr-code` 4.7M, `simplesoftwareio/simple-qrcode` 1.7M | 🆕 [qr_codes](#11-qr_codes-a-code-for-any-page) |
| 7 | PDF | `dompdf/dompdf` 17.1M, `barryvdh/laravel-dompdf` 10M, `mpdf/mpdf` 4.6M, `spatie/browsershot` 3M, `spatie/laravel-pdf` 1.4M | 🆕 [pdf](#10-pdf-documents-from-templates) |
| 8 | Sign-in and API tokens | `laravel/sanctum` 17.8M, `@clerk/nextjs` 16.8M, `laravel/fortify` 9M | ✅ |
| 9 | MCP server | `laravel/mcp` 14M | ✅ mcp module |
| 10 | CAPTCHA | `@marsidev/react-turnstile` 15.5M, `@hcaptcha/react-hcaptcha` 7.7M | ✅ Turnstile (other providers under [smaller additions](#smaller-additions)) |
| 11 | Event calendars | `@fullcalendar/react` 12.6M, `spatie/icalendar-generator` 1M, `spatie/calendar-links` 381k | ✅ [events](../features/events.md) (the calendar module is the editorial schedule) |
| 12 | Payments | `stripe/stripe-php` 11.3M, `laravel/cashier` 3.1M, `@polar-sh/sdk` 2.1M, `@lemonsqueezy/lemonsqueezy.js` 617k | 📋 [building blocks](building-blocks.md) (payments, memberships) |
| 13 | Roles and permissions | `spatie/laravel-permission` 11M | ✅ |
| 14 | Error tracking | `sentry/sentry-laravel` 10.7M, `bugsnag/bugsnag-laravel` 1M | 🟡 traces export to Sentry. ✅ [insights](../features/insights.md) |
| 15 | Image processing | `intervention/image` 10.5M, `spatie/image-optimizer` 5.4M | ✅ |
| 16 | Real-time | `pusher/pusher-php-server` 10.4M, `laravel/reverb` 6.6M, `@liveblocks/react` 2M | ✅ Reverb, and [co-editing](#16-co_editing-two-people-in-one-page) |
| 17 | Social login | `laravel/socialite` 10.2M | ✅ |
| 18 | Markdown content | `@next/mdx` 9M, `@nuxtjs/mdc` 1.6M, `@nuxt/content` 1.3M | ✅ |
| 19 | Queue dashboard | `laravel/horizon` 8.9M | 🟡 failed jobs. ✅ [insights](../features/insights.md) |
| 20 | Icons | `blade-ui-kit/blade-icons` 8.3M, `@nuxt/icon` 6.3M | ✅ |
| 21 | Feature flags and A/B tests | `@openfeature/web-sdk` 7.4M, `laravel/pennant` 2.7M, `@growthbook/growthbook-react` 2.5M | ✅ [feature_flags](../features/feature-flags.md) |
| 22 | Admin panel builder | `filament/filament` 7.2M, `backpack/crud` 172k | ✅ `npm run make:resource` |
| 23 | OAuth server | `laravel/passport` 7.2M | 📋 [API writes](api-writes.md) |
| 24 | Activity log | `spatie/laravel-activitylog` 6.4M, `owen-it/laravel-auditing` 2.5M | ✅ audit log |
| 25 | Money | `moneyphp/money` 6.2M, `brick/money` 2.5M | ✅ [field types](../features/content-types.md#phone-numbers-money-addresses-and-opening-hours) |
| 26 | Fonts | `@nuxt/fonts` 6.2M | ✅ |
| 27 | Colour mode | `@nuxtjs/color-mode` 5.5M | ✅ |
| 28 | SMS | `twilio/sdk` 5.3M, `laravel/vonage-notification-channel` 268k | 🆕 [sms](#13-sms-a-notification-channel) |
| 29 | Request monitoring | `laravel/telescope` 4.9M, `laravel/nightwatch` 3.1M, `laravel/pulse` 2.2M | ✅ [insights](../features/insights.md) |
| 30 | UI library | `@nuxt/ui` 4.8M | ✅ |
| 31 | Translations | `@nuxtjs/i18n` 4.7M, `spatie/laravel-translatable` 2.4M | ✅ |
| 32 | Booking | `@calcom/embed-react` 4.3M, `spatie/opening-hours` 322k | 🆕 [bookings](#12-bookings-appointments-in-free-slots) |
| 33 | Visitor location | `geoip2/geoip2` 3.9M, `torann/geoip` 691k, `stevebauman/location` 571k | ✅ [analytics](../features/analytics.md#countries) |
| 34 | Search | `laravel/scout` 3.8M, `meilisearch/meilisearch-php` 2.1M | ✅ |
| 35 | Image optimisation | `@nuxt/image` 3.4M | ✅ |
| 36 | Phone numbers | `propaganistas/laravel-phone` 2.9M | ✅ [field types](../features/content-types.md#phone-numbers-money-addresses-and-opening-hours) |
| 37 | Notification services | `laravel/slack-notification-channel` 3.2M, `@knocklabs/react` 2.1M | ✅ |
| 38 | Backups | `spatie/laravel-backup` 2.4M | ✅ |
| 39 | Sitemap, robots, SEO | `@nuxtjs/sitemap` 1.9M, `@nuxtjs/robots` 1.6M, `spatie/laravel-sitemap` 1.3M, `@nuxtjs/seo` 737k | ✅ |
| 40 | Third-party scripts | `@nuxt/scripts` 1.7M | ✅ |
| 41 | Health checks | `spatie/laravel-health` 1.5M, `spatie/laravel-schedule-monitor` 545k | 🟡 `doctor`, `/health`. ✅ [insights](../features/insights.md) |
| 42 | Log viewer | `opcodesio/log-viewer` 1.3M | ✅ [insights](../features/insights.md) |
| 43 | Settings | `spatie/laravel-settings` 1.3M | ✅ |
| 44 | Multi-tenancy | `stancl/tenancy` 1.3M | ✅ multi-site |
| 45 | Impersonation | `lab404/laravel-impersonate` 1.3M | ✅ |
| 46 | Web push | `laravel-notification-channels/webpush` 1.1M, `laravel-notification-channels/fcm` 725k | ✅ [web_push](../features/web-push.md) |
| 47 | Webhooks | `spatie/laravel-webhook-client` 1.1M, `spatie/laravel-webhook-server` 822k | ✅ outgoing. 📋 incoming, in [API writes](api-writes.md) |
| 48 | Metrics export | `spatie/laravel-prometheus` 265k | ✅ [insights](../features/insights.md) |
| 49 | Accessibility checks | `@nuxt/a11y` 197k | 🆕 [accessibility](#14-accessibility-a-check-of-every-page) |
| 50 | Surveys and feedback | `@formbricks/js` 172k | 🆕 [feedback](#15-feedback-polls-and-was-this-helpful) |

In short:

- **We have 25 of the 50**, and part of 6 more.
- **Three are planned elsewhere:** payments, the OAuth server and incoming webhooks.
- **That leaves 16 pieces of work:** 14 new modules, plus new field types and additions to the analytics module. They are below, in the order we'd build them: what the most sites need, or what makes running a site safer, comes first.

## Principles

These are the same as for the building blocks:

- **One feature per module.** A module declares `requires` only for what it really uses.
- **Hooks, not knowledge.** A module reaches other modules through hooks. The core never names it.
- **Private by default.** Nothing reaches a third party until staff set it up. Anything that runs in visitors' browsers waits for consent where the law needs it, through the consent module.
- **The CSP stays strict.** Every outside origin is declared through `csp()` or `csp_now()`.
- **The usual bar for each module:**
  - feature tests for each rule, with rules numbered in [business rules](../business-rules.md)
  - Japanese strings
  - a guide in `docs/features/`
  - a demo in the examples module
  - AI tools where staff would use them
  - `personal_data` and `forget` for anything it keeps about people

## The modules

### 1. `insights`: how the site is running

**Done:** [Insights](../features/insights.md).

**Like:** Pulse, Telescope, Horizon, Nightwatch, Sentry, Log Viewer, Laravel Health, Schedule Monitor and Prometheus.

**Why first:** without it, staff learn about slow pages, a stuck queue or a failing scheduled task from their visitors.

What Admin → System → Insights shows:

- **Requests:** the slowest routes and how often each fails, from the framework's [tracing](https://laravel.com/rust/docs/tracing) spans. They are sampled and kept as counts per minute, not one row per request.
- **Database:** the slowest queries, normalised so that `WHERE id = 3` and `WHERE id = 4` count as one, with where in the code they came from.
- **Queue:**
  - waiting and running jobs per queue
  - throughput and wait time
  - failed jobs, with the screen that's already in the admin moved here
- **Scheduled tasks:** each task's last run, how long it took and whether it failed. A task that didn't run when it should have gets a notice, the way Schedule Monitor works.
- **Errors:** exceptions grouped by type and place, with a count, first seen, last seen and a sample trace. Request data is cut to what's safe to keep, using `request_info::without_tokens`.
- **Logs:** the app's log files, read through the framework's [logging](https://laravel.com/rust/docs/logging) configuration. They can be searched, filtered by level, request ID and job, and followed live over Reverb.
- **Health:** today's `doctor` checks as a screen and on a schedule, with a notice when one goes from passing to failing.

Outside the admin:

- **Prometheus:** `/metrics` in Prometheus format, behind the same token as `/health`.
- **Forwarding errors:** an optional Sentry or Bugsnag address. Tracing can already export to Sentry; this module adds errors.

**Data:**

- Counts are added up per minute and rolled into hours after a day.
- Everything is deleted after 7 days by default (`INSIGHTS_KEEP_DAYS`), by `cms:prune`.
- Nothing about visitors is kept beyond the path. IP addresses and user agents are not stored.

**Done when:** a slow query on a test route shows on the screen, a failing scheduled task sends a notice, and with the module removed the kernel still builds and the failed jobs screen is back where it was.

### 2. `ai`: a writing assistant in the editor

**Done:** [AI writing assistant](../features/ai.md): writing help, the provider settings, the budget, rate limit and audit, and `complete` for other modules. Still to do: alt text for media-library images, draft translations, an AI content check, and a plugin capability.

**Like:** Laravel AI, the Vercel AI SDK, Prism and openai-php.

MCP lets an outside assistant work in the CMS. This module brings a model into the admin itself.

**Staff choose a provider in Admin → Settings → AI:**

- Anthropic by default (Claude Sonnet 5.5 for writing and Haiku 5.5 for short tasks).
- OpenAI, or any OpenAI-compatible address (Ollama, a local server) for sites that keep text in-house.
- The key is stored encrypted, the way other module secrets are.

**What the editor offers:**

- **Writing help:** shorter, simpler, a summary, a headline or a search description, a fixed spelling or tone, in the page's own language. Each comes back as a suggestion to accept or not. It's never saved by itself.
- **Alt text** for images in the media library, offered as a draft for staff to check.
- **A draft translation** of a page into another site language. It's saved as a draft translation through the usual editing rules, so approvals and locks apply.
- **Content checks:** an optional check that flags unclear sentences and missing context, through `content_checks`.
- **For other modules and plugins:** a `PageHooks` panel, and an `ai::complete` helper so modules and plugins get the same provider and budget. Plugins would get it as a new capability that staff approve, like HTTPS hosts.

**Limits:**

- **Who:** only people with `ai.use`.
- **Budget:** a monthly limit in tokens per site, shown in the admin.
- **Audit:** each request is in the audit log, with the action and the page but not the text.
- **Rate limit:** requests are rate limited per person.
- **Privacy:** visitor data is never sent. Only what the editor sees is sent, and only when someone presses a button.

**Done when:** an editor gets a search description suggestion for a page, accepts it, and the change is a normal revision. With no key set, the buttons don't appear at all.

### 3. `feature_flags`: switches and A/B tests

**Done:** [Feature flags and A/B tests](../features/feature-flags.md). Flags are made in the admin rather than listed from `#[flag]` functions (the CMS defines none, and the framework stores each scope's first answer, which admin rules would have to purge). The goal was a page's path at first; a link clicked, a `data-goal` name and a form sent came with the analytics additions. Versions of a page's hero, rather than a block, are still to do.

**Like:** Pennant, GrowthBook, OpenFeature and Vercel Flags.

The framework already has [feature flags](https://laravel.com/rust/docs/feature-flags): `#[flag]`, a features table, and checks per user or scope. This module puts them in the admin and adds experiments.

- **Admin → System → Flags:** every flag that the code and the modules define, each with its current value. Staff can turn a flag on for everyone, for some roles, for a share of visitors, or per site. Every change goes into the audit log.
- **On the site:** a flag can show or hide a block (a block setting "Show when flag … is on"). Flags reach Vue through `modules.feature_flags`, so templates can check them too.
- **Experiments:**
  - Two or more versions of a block, or of a page's hero.
  - The split is stable per visitor, from a cookie set only after consent, or from the session for signed-in people.
  - The result is counted against a goal from the analytics module: a page reached, a form sent, a link clicked.
  - The admin shows each version's conversion rate and how sure that is. Staff end an experiment by keeping one version.
- **Rules:**
  - No third party is involved, and no personal data is kept.
  - A visitor without consent always sees the first version and isn't counted.
  - Bots aren't counted (`support::bots`).

**Done when:** a block is shown to half the visitors, the overview shows the two conversion rates, and keeping the winner turns the experiment into a normal block.

### 4. `exports`: any list as CSV or Excel

**Done:** [Exports](../features/exports.md), for the inbox (a form's submissions), comments, redirects and the audit log. The newsletter keeps its own export, which its import reads back. Pages, entries and the 404 log, large exports on the queue, times in the person's time zone (the CMS has none yet) and importing spreadsheets are still to do.

**Like:** Laravel Excel, PhpSpreadsheet, `league/csv` and Simple Excel.

- **Export from the admin:** an "Export" button on the admin lists, following each list's own filters and search. The lists are pages, entries of any type, form submissions, newsletter subscribers, comments, the audit log, redirects and the 404 log.
- **Formats:** CSV and Excel (`.xlsx` through the `rust_xlsxwriter` crate), with the person's language in column headers and dates in their time zone.
- **Large exports** run on the queue. The person gets a notice with a download link that works once, for 24 hours. The file is on the private disk and deleted afterwards.
- **For other modules:** an `exports()` hook, so a module offers its own lists without the exports module knowing them.
- **Rules:**
  - Each export checks the same permission as the list.
  - It's written to the audit log, because exports are where personal data leaves the site.
- **Import:** the import module learns Excel and CSV files for content types, with the columns matched to fields in a preview step before anything is saved.

**Done when:** an editor exports the filtered submissions of one form as Excel, the file opens with the right headers in Japanese, and someone without the form permission gets a 403.

### 5. `events`: dates people can come to

**Done:** [Events](../features/events.md). Sign-ups use the module's own short form (name and email, with the forms module's honeypot) rather than a form from the forms module, because a date, places left and a waiting list don't fit a general form. The place is text until `maps` adds locations.

**Like:** FullCalendar, iCalendar Generator, Calendar Links and Google Calendar.

The calendar module plans publishing. This module is for events on the site.

- **The event type:** an "Event" content type with:
  - a start, an end and a time zone
  - all-day events
  - repeats (weekly, monthly, until a date, with exceptions)
  - a place, which is a map location once `maps` is installed
  - an online link
  - a capacity
- **Pages on the site:**
  - `/events` as a list and as a month or week grid
  - past events kept but moved down
  - JSON-LD `Event` markup for search engines
- **Calendars:**
  - an iCalendar feed of all events (`/events.ics`) and of each tag
  - "Add to calendar" links for Google, Outlook and Apple on each event
- **Sign-ups (optional):** per event, through a form from the forms module, with the capacity enforced, a waiting list, and a reminder email the day before using the email module's templates.
- **A block:** "upcoming events", filtered by tag.

**Done when:** a weekly event with one cancelled date shows correctly in the grid and in Google Calendar through the feed, and a sign-up past capacity goes on the waiting list.

### 6. `maps`: places on a map

**Done:** [Maps](../features/maps.md). The location field is a field kind of the pages module, and modules can now give a field kind its own input and view (`fields/<kind>.vue`). Any MapLibre style with a key stands in for Google Maps and Mapbox, whose own styles are still to do. Providers that set cookies wait behind a **Show the map** button rather than the consent banner. Events' place stays text for now.

**Like:** the Google Maps loader, Leaflet and MapLibre.

- **A location field:** for content types, with a place name, an address and coordinates. It's picked on a map in the editor, or found by typing an address.
- **A map block:** one place or many, such as all entries of a type with a location, making a store locator or a directory.
- **Map tiles:**
  - MapLibre GL in the browser, with OpenFreeMap tiles by default, so there's no key and no tracking.
  - A self-hosted Protomaps file (`.pmtiles` on the media disk) for sites that want no outside requests at all.
  - Google Maps or Mapbox if staff add a key.
  - Outside tile hosts are added to the CSP only when chosen, and wait for consent when the provider sets cookies.
- **Finding addresses:**
  - Nominatim by default, used within its policy: one request a second, cached, and only from the server, never from visitors' browsers. Photon or Google if set up.
- **Accessibility:** a map always has a text list of its places beside it, so it isn't the only way to see them.

**Done when:** an editor sets a shop's address, the map block shows it with no third-party request on the page when self-hosted tiles are chosen, and the CSP report screen stays empty.

### 7. Field types: phone, money, address and hours

**Done:** [Phone numbers, money, addresses and opening hours](../features/content-types.md#phone-numbers-money-addresses-and-opening-hours). They're `FieldKind`s of the pages module, like the location field, rather than `page_fields`, which are settings-style fields on every page. The site's country and time zone are the pages module's settings. With `maps`, an address put on the map shows a map and joins map blocks. The read API doesn't return content type fields yet, for any kind, and the importer reads front matter only.

**Like:** Laravel Phone, `moneyphp/money`, `brick/money` and Opening Hours.

These are new field kinds in the pages module, added through `page_fields`, not a module of their own:

- **Phone:** stored as E.164 through the `phonenumber` crate and checked for the site's default country. It's shown in the local format, as a `tel:` link.
- **Money:** an amount in minor units plus a currency. It's shown in the visitor's language with `Intl.NumberFormat`. There's no conversion.
- **Address:** street, city, region, postal code and country, with the country's own order when shown. It becomes a location once `maps` is installed.
- **Opening hours:**
  - a week of times
  - exceptions by date
  - "open now" worked out on the server in the site's time zone
  - JSON-LD `openingHoursSpecification`
- **Every new field type** works in revisions, approvals, translations, the API and the importer, like the existing ones.

**Done when:** each field type round-trips through a revision, a translation and the API, and "open now" is right across midnight and on an exception date.

### 8. `web_push`: browser notifications

**Done:** [Browser notifications](../features/web-push.md). The module serves its own small service worker on `/web-push/` rather than using the web_app module's, so it needs only `pages` and `notifications` and works in the admin, which has no web app. It uses `web-push-native` (pure Rust) instead of the `web-push` crate, which needs OpenSSL, and sends through the framework's HTTP client. The Browser column follows the bell until someone chooses otherwise. A post's push is in the site's main language, and there's no list of subscribers in the admin yet.

**Like:** the Web Push and FCM notification channels.

- **For staff:** a "Browser" channel next to email and chat in each person's notification choices. It uses the service worker the web_app module already installs, and the `web-push` crate with VAPID keys made by `web_push:keys`.
- **For visitors:**
  - an opt-in to hear about new posts, all or by tag, from a button. It never appears as a prompt on page load.
  - A post going live (`PageWentLive`) sends one push to subscribers, on the queue, in batches.
- **Subscriptions** are kept per browser:
  - removed when the push service says they're gone
  - in the data export, and deleted with the account
- **Requires:** `web_app` and `notifications`.

**Done when:** a staff member gets a push for a proposed change, a visitor subscribed to a tag gets one when a post with that tag goes live, and an expired subscription is removed after the first failed push.

### 9. Analytics: countries, goals and Web Vitals

**Like:** GeoIP2, Location, `@nuxtjs/web-vitals`, Vercel Speed Insights and UTM capture.

These are additions to the analytics module, not a new one:

- **Countries:**
  - from a local database (DB-IP Lite by default, which needs no key; MaxMind GeoLite2 if staff add a licence key)
  - read with the `maxminddb` crate and refreshed monthly by a scheduled task
  - only the country is kept, never the IP address
- **Campaigns:** `utm_source`, `utm_medium` and `utm_campaign` counted per visit, as counts only.
- **Goals:**
  - a page reached, a form sent, a link or button clicked (a `data-goal` attribute)
  - shown on the overview
  - used by `feature_flags` experiments
- **Web Vitals:**
  - LCP, INP and CLS measured in visitors' browsers with the `web-vitals` library, sent with `sendBeacon`
  - kept as the 75th percentile per page and day
  - the slowest pages flagged on the overview
- **Rules:**
  - Bots are left out.
  - Nothing here sets a cookie or needs consent.

**Done when:** the overview shows visits by country and the 75th-percentile LCP of the slowest pages, and the database holds no IP address.

**Done:** [Analytics](../features/analytics.md). Goals are set by staff under Admin → System → Goals rather than taken from any `data-goal` the browser sends, so nothing but the site's own goals is stored, and the browser reports them by id. A page goal is read from the page views instead of being reported. A link is a goal by its address as well as by `data-goal`, so editors need no HTML for the common case; page content keeps `data-goal` on links only. Experiments take a path, a link, a name or `form:<slug>` as their goal. The country database is checked daily and fetched when a month old, so a new install gets it the same day. INP and CLS count for the page a visitor opened, as LCP does.

### 10. `pdf`: documents from templates

**Like:** dompdf, Browsershot, Laravel PDF and mPDF.

- **The engine:** PDFs are made in Rust with [Typst](https://typst.app) (the `typst` crates), with no headless Chrome to install or keep patched. The site's fonts and its accent colour go into a base template.
- **Uses:**
  - **Printable pages:** a "PDF" link on pages of chosen types, such as menus, price lists, event programmes and handouts. It's made from the page's fields and Markdown, cached until the page changes.
  - **Documents for other modules:** a `pdf::render(template, data)` helper, for future modules such as receipts from `payments`, tickets from `events` or certificates.
- **Templates** are kept like email templates, with versions and a preview in the admin.
- **Files** go to the media disk, so S3 works.

**Done when:** a page with a table and an image becomes a PDF in the site's fonts in under a second, and saving the page makes the next request build a new one.

**Done:** [PDF](../features/pdf.md). A demo menu page with two tables typesets in 0.3 seconds in a debug build, in Inter and Lora, and a kept PDF is served from the media disk until anything in it changes. The site's fonts come from the `fonts` module's built files, so the module requires it; with the system font, PDFs use Libertinus Serif, which Typst ships. Templates are versions of Typst markup, saved only when they typeset. The preview shows the first pages as pictures, because the admin's pages can't be shown in a frame. Images come only from the media library, other modules' blocks are left out, and no fonts for Japanese, Chinese or Korean are bundled.

### 11. `qr_codes`: a code for any page

**Like:** Bacon QR Code, Endroid QR Code and Simple QrCode.

The `qrcode` crate is already used for two-factor setup. This module puts it to work for content:

- **For editors:** a "QR code" button in the editor gives SVG or PNG for print, pointing at the page's address with optional campaign tags (counted by analytics).
- **On the site:** a `qr` block shows a code for any link.
- **Short addresses:** `/q/{code}`, so a printed code still works after a page's slug changes. They're resolved through the redirects module when it's installed.

**Done when:** a printed code keeps working after the page is renamed, and its visits show as their own campaign.

**Done:** [QR codes](../features/qr-codes.md). The short address names the page by id, so it follows renames and moves without the redirects module, which isn't needed for it. A code can send visitors to one language. The `qr` block's picture is served by a signed `/qr.svg`, because the page sanitizer keeps neither inline SVG nor `data:` images, and the signature keeps the site from drawing codes for anyone's link. Codes are listed under Admin → Pages → QR codes for staff with `qr_codes.manage`, and SVGs draw each row's dark modules as one rectangle, about half the size.

### 12. `bookings`: appointments in free slots

**Like:** Cal.com embeds, Opening Hours and Filament calendars.

- **What can be booked:** staff define bookable things (a consultation, a room, a table) with:
  - a length
  - a gap between bookings
  - opening hours, using the hours field from item 7
  - closed days
  - how far ahead people can book
- **For visitors:**
  - free slots in their time zone
  - booking with name and email, or signed in
  - a confirmation email with an `.ics` file
  - a link to cancel or move the booking
  - a reminder the day before
- **For staff:** a day and week view in the admin, with bookings made by hand. A booking can be confirmed by staff before it counts.
- **Calendar sync:** the staff calendar can be followed as a private iCalendar feed. Two-way Google or Microsoft sync is left for later.
- **Rules:**
  - Two people can't take the same slot: a unique index on resource and start time, checked in a transaction.
  - Bookings are in the data export and deleted with the account.
- **Payment** is left out of this module. Once `payments` exists, a booking can need a payment first.

**Done when:** two visitors pressing the last slot at once get one booking and one "just taken" message, and a moved booking sends the new `.ics` file.

**Done:** [Bookings](../features/bookings.md). A "resource" is a service with its own hours and time zone, and the unique index is on the service and the time a booking holds, which is emptied when it's cancelled so the time can be booked again. Slots come from the pages module's hours through a new `Hours::periods`. A service can ask staff to confirm bookings, which hold their time meanwhile. Staff booking by hand may choose any clear time, not only a slot. The admin shows one week at a time (a day view wasn't needed beside it), and the staff feed is one signed address for the whole site.

### 13. `sms`: a notification channel

**Like:** the Twilio SDK and the Vonage channel.

The framework has [SMS](https://laravel.com/rust/docs/sms) with Telnyx and room for other senders. This module adds Twilio and Vonage senders and puts SMS in the CMS:

- **A channel:** an "SMS" notification channel, chosen per kind like email, for people who added a verified phone number. The number is checked with a code by SMS.
- **For other modules:** an `sms::send` helper, such as for `bookings` reminders.
- **A spending limit:** a monthly limit on messages per site, because SMS costs money per message.
- **Not for sign-in:** SMS is not offered as a second factor. It's weaker than the app and passkeys the CMS already has.

**Done when:** a booking reminder goes out by SMS through the fake sender in tests, and the monthly limit stops the next one with a notice to admins.

**Done:** [Text messages](../features/sms.md). The helper is in the kernel (`support::texts`) with a module hook behind it, so `bookings` texts without depending on `sms`. Twilio and Vonage are called from the module with the HTTP client, since the framework's senders are a closed list. The limit counts per calendar month in UTC, and held texts are counted too, so the notice goes once. The number is checked with a six-digit code (15 minutes, five tries), and only its last three digits are kept with each text.

### 14. `accessibility`: a check of every page

**Like:** `@nuxt/a11y` and axe-based checkers.

The editor's content checks look at what an editor writes. This module looks at the pages as the site renders them, the way the link checker does:

- **The checks:**
  - missing alt text
  - empty links and buttons
  - skipped heading levels
  - colour contrast of the site's theme, both light and dark
  - form fields without labels
  - a missing page language
- **How it runs:** it renders each live page through `render_preview`, checks the HTML on the server, and lists problems per page in Admin → Accessibility with how to fix them. It runs on a schedule and after a page is saved.
- **Theme contrast** is checked once per theme change against WCAG AA, and the result is shown in the theme settings.

**Done when:** a page with an image without alt text and a link with no text shows both problems, and fixing them clears the page on the next run.

**Done:** [Accessibility](../features/accessibility.md). It checks each page's body as the site renders it (`render_preview` returns Inertia props, not HTML, so the module renders the body the same way the page does), and the page language by the site's HTML template. There is no theme settings screen, since the theme is the stylesheet, so the contrast is shown on Admin → Accessibility, read from `resources/css/site.css` as built. Saving a page checks it at once, and the overview shows how many pages have problems to fix.

### 15. `feedback`: polls and "was this helpful?"

**Like:** Formbricks.

- **"Was this helpful?":** a yes or no under pages of chosen types, with an optional comment. Staff see the pages people found least helpful.
- **Polls:** a `poll` block with one or several choices. Results update live through Reverb and can be shown to voters after voting or only to staff.
- **Votes:**
  - one per visitor, from a hashed fingerprint that changes daily (`support::fingerprint`), or one per account
  - no cookie needed
- **Comments** go through the same spam checks as the comments module.

**Done when:** a poll's results update in two browsers at once, and a second vote from the same visitor that day is refused.

**Done:** [Feedback and polls](../features/feedback.md). The daily hash is `support::fingerprint::visitor` in the kernel, so other modules can count visitors the same way. A poll's block is plain text in the page's HTML, so cached pages stay the same for everyone; the module's page section turns each into a form and asks for what this visitor already sent. A vote's broadcast carries no counts, since some polls keep their results for staff. Polls are named by an optional `key`, or their place on the page.

### 16. `co_editing`: two people in one page

**Like:** Liveblocks, and Yjs with Tiptap or Lexical.

This is the largest piece in this plan and the one most worth a separate design first.

Today:

- Page locks stop two people from overwriting each other.
- Presence shows who's on a page.

Co-editing would let them edit the same page at once:

- **The model:** Yjs documents (the `yrs` crate on the server) synced over Reverb.
- **Saving:** still through the editing rules, so a save is a normal revision, and approvals still apply.
- **The first step is a design note**, not code. It has to answer:
  - how Markdown and blocks map to a shared document
  - what happens to a page lock
  - how a proposed change works while two people type

**Done when:** the design note is agreed. The module's own "done when" comes from it.

**Design note:** [Co-editing](co-editing.md), agreed with its three questions settled: a writer working in a live page locks it against publishing, behind a warning a publisher can override; unsaved work is kept for 14 days; and the Markdown tab is read-only while a page is shared.

**Done:** [Co-editing](../features/co-editing.md). The server keeps each page's Yjs document with `yrs` and passes changes on over the page's presence channel; cursors and open block forms are whispers, named by the WebSocket server's record of the sender. The first browser in starts the document from the saved page and checks the body survives the visual editor, or the page keeps its lock. The pages module gained three `PageHooks` (`editing_session`, `session_saving`, `session_saved`) and an `EditingSession.vue` slot, and knows nothing of Yjs. Translations and content model entries keep the lock for now.

## Smaller additions

These are too small for a module, or belong in one that exists. They're done when someone needs them:

- **More bot checks:** hCaptcha and ALTCHA (proof of work, no third party) as choices next to Turnstile, in `support::turnstile`, renamed `support::bot_check`.
- **Sign-in alerts:** an email when someone signs in from a new browser, with a link to end that session. This copies `rappasoft/laravel-authentication-log`, and belongs with the account flows.
- **A knowledge base:** a docs-style theme for a content type, with a sidebar of nested pages, a table of contents, and previous and next links, like Nextra or LaRecipe. It's mostly a site layout over the pages that exist.

## Left out on purpose

| What | Why |
| --- | --- |
| Payments, subscriptions, memberships | In the [building blocks](building-blocks.md) plan |
| An OAuth server and incoming webhooks | In the [API writes](api-writes.md) plan |
| A shop (orders, carts, shipping), like Lunar or Bagisto | A business of its own. A site that needs one builds that module on top of `payments`. |
| Hosted auth (Clerk, Supabase, Firebase) | Accounts are part of the CMS, and they're where permissions and the audit log start |
| Admin builders (Filament, Nova) | The generators and the module system already do this job |
