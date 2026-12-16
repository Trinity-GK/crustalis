# Feature guide

One page per feature, each with what it's for, how staff use it in the admin, the settings involved, examples for developers, and its limits. The reference pages in [docs/](../README.md) have the full detail: every environment setting is in [configuration.md](../configuration.md), and every rule the app enforces, with the test that proves it, is in [business-rules.md](../business-rules.md).

Labels such as **Admin → Pages** are the admin sidebar's. **Settings → …** under your name is your own account, on whichever service you're signed in to. Commands are shown as `cargo run -- <command>`; with the `laravel` CLI installed, `laravel <command>` does the same.

## Content

| Page | What it covers |
| --- | --- |
| [Pages](pages.md) | Writing, nesting, scheduling, tagging and duplicating pages |
| [Revisions](revisions.md) | The saved versions of a page, and restoring one |
| [Approvals and checks](approvals.md) | Changes waiting for a publisher, and the Checks panel |
| [Translations](translations.md) | A page in each of the site's languages |
| [Trash](trash.md) | Deleting, restoring and purging pages |
| [Markdown and blocks](markdown-and-blocks.md) | The visual and Markdown editors, what a body may contain, and the hero, call to action and gallery blocks |
| [Content types and fields](content-types.md) | Posts and other types, their fields, and module page fields |
| [Page locks](page-locks.md) | Who is editing, taking over, and saves that would overwrite someone |
| [Showcase mode](showcase.md) | A demo on made-up data where people can sign in and nothing is saved |

## Media

| Page | What it covers |
| --- | --- |
| [Media library](media-library.md) | Uploads, documents, folders, search and where a file is used |
| [Focal points and crops](image-framing.md) | Framing an image without changing the file |
| [Responsive images](responsive-images.md) | `<Image>`, presets, `IMAGE_FORMATS`, image providers, placeholders and Prepare sizes |

## Users and security

| Page | What it covers |
| --- | --- |
| [Users](users.md) | Accounts, sign-up, email confirmation, suspending, and signing in as a customer |
| [Roles and permissions](roles-and-permissions.md) | Built-in roles, custom roles and checking a permission in code |
| [Two-factor authentication](two-factor.md) | Authenticator apps, recovery codes and the staff requirement |
| [Passkeys](passkeys.md) | Signing in with a fingerprint, face or device PIN |
| [Magic links](magic-links.md) | One-time sign-in links by email |
| [Social sign-in](social-sign-in.md) | Google, GitHub and Microsoft accounts |
| [Sudo mode](sudo-mode.md) | Confirming the password before sensitive actions |
| [Sessions and devices](sessions.md) | Where you're signed in, and signing out other devices |
| [Audit log](audit-log.md) | Who did what, and recording your own entries |
| [Your data](your-data.md) | Downloading what the CMS keeps about you, and deleting an account |
| [Content security policy](csp.md) | The policy, nonces, and adding an origin |

## Site features

| Page | What it covers |
| --- | --- |
| [Menus](menus.md) | The main and footer menus, submenus and icons |
| [UI kits](ui-kits.md) | The site's components from shadcn-vue, Reka UI, Nuxt UI, PrimeVue, Vuetify, plain Tailwind or none, chosen at setup |
| [Email delivery](email-delivery.md) | The email provider (Resend, Postmark, Mailgun, SendGrid, Brevo, SMTP), chosen and tested in the admin |
| [Site settings](site-settings.md) | Name, tagline, fonts, publishing checks and module settings |
| [Third-party scripts](third-party-scripts.md) | Analytics or marketing scripts behind a consent banner |
| [SEO](seo.md) | Titles, descriptions, share images, structured data, robots.txt and old addresses |
| [Sitemap](sitemap.md) | `/sitemap.xml` from every module's public pages, and choosing what it lists |
| [Search](search.md) | Site search, and switching to Meilisearch or Typesense |
| [Page cache](page-cache.md) | What the site caches and when it refreshes |
| [Multi-site](multi-site.md) | Several sites on one installation (partly built) |
| [Live updates](live-updates.md) | WebSockets, live props, presence and whispers |

## Modules

| Page | What it covers |
| --- | --- |
| [The module system](module-system.md) | Adding, removing and writing modules; presets; modules from other repositories |
| [Analytics](analytics.md) | Page views without cookies, on the overview |
| [Click paths](clicks.md) | Each visitor's pages and clicks that day, without cookies, under Admin → Clicks |
| [API](api.md) | Personal access tokens and the read-only JSON API |
| [Calendar](calendar.md) | Scheduled and published content by day; drag to reschedule |
| [Comments](comments.md) | Comments under posts and pages, with moderation |
| [Reports](reports.md) | Members report what shouldn't be there; staff resolve it in one queue |
| [Profiles](profiles.md) | Members' public pages, opt-in: handle, picture, bio, links and their latest comments |
| [Submissions](submissions.md) | Members post entries of the types staff open, reviewed before they go live |
| [Contact form](contact.md) | `/contact` and the Messages inbox |
| [CSP reports](csp-reports.md) | Policy violations browsers report |
| [Insights](insights.md) | Slow routes and queries, the queue, scheduled tasks, errors, the log and `/metrics` |
| [Email templates](email.md) | MJML templates with the site's email style, a live preview and versions |
| [Examples](examples.md) | One working demo per feature |
| [Feeds](feeds.md) | Atom feeds for the site and each tag |
| [Forms](forms.md) | Forms built in the admin, on pages with a block |
| [Import](import.md) | WordPress exports and Markdown files |
| [Broken links](link-checker.md) | Links in published pages that lead nowhere |
| [Accessibility](accessibility.md) | Every live page checked for alt text, wordless links and buttons, heading levels and form labels, and the theme's colour contrast |
| [Co-editing](co-editing.md) | Several people in one page at once, with each other's cursors, and unsaved work kept for 14 days |
| [Feedback and polls](feedback.md) | "Was this page helpful?" under chosen pages, and a poll block with live results; one answer a day per visitor, without a cookie |
| [AI assistants (MCP)](mcp.md) | AI assistants (MCP clients) working as you |
| [Feature flags and A/B tests](feature-flags.md) | Switch features per role or share of visitors, and test versions of a block |
| [Exports](exports.md) | Download admin lists as Excel or CSV, with their filters, in the reader's language |
| [Maps](maps.md) | Places on maps: a location field, map blocks and store locators, tiles without a key or self-hosted, and address search on the server |
| [Events](events.md) | Events with repeats and time zones, a calendar, iCalendar feeds and sign-ups with a waiting list |
| [PDF](pdf.md) | Printable pages as PDFs in the site's fonts, and documents from Typst templates staff can change |
| [Text messages](sms.md) | Notices by text to staff with a checked number, booking reminders by text, Twilio and Vonage, and a monthly limit per site |
| [Bookings](bookings.md) | Appointments in free slots of opening hours, with calendar files, moving and cancelling by link, reminders and a staff week view |
| [QR codes](qr-codes.md) | Codes for print that follow a page when it moves, counted as their own campaign, and a QR block for any link |
| [AI writing assistant](ai.md) | Search descriptions, headlines, summaries and plainer text in the page editor |
| [Newsletter](newsletter.md) | Double opt-in sign-up and campaigns |
| [Plugins](plugins.md) | Signed packages admins install and switch on per site: settings, permissions, blocks, links and sandboxed code |
| [Preview links](previews.md) | Sharing a draft with someone without an account |
| [Rate limits](rate-limits.md) | How often each visitor may ask for an address, set by staff |
| [Response cache](response-cache.md) | Whole pages kept for visitors until the data they show changes |
| [Addresses](addresses.md) | Languages in addresses (`/en/`, `/jp/`), slug rules, tidying mistyped addresses |
| [Redirects and the 404 log](redirects.md) | Hand-made redirects, and the addresses that weren't found |
| [Installable web app](web-app.md) | Manifest, icons and an offline page |
| [Webhooks](webhooks.md) | Signed JSON to other services when content changes |
| [Notifications](../notifications.md) | The bell in the admin, emails, each person's choices, and sending notices from a module |
| [Browser notifications](web-push.md) | Staff notices in the browser, and new posts for visitors who ask, all or by tag |

## Developer tools

| Page | What it covers |
| --- | --- |
| [Generators](generators.md) | `npm run make:*` for modules, pages, resources, models and migrations |
| [Events and listeners](events-and-listeners.md) | The core's events, and reacting to them with `#[listener]` |
| [Writing tests](writing-tests.md) | Feature tests, factories and fakes |
| [Local CI and the pre-push hook](local-ci.md) | `npm run ci` and the checks before every push |

## Operations

| Page | What it covers |
| --- | --- |
| [Updating the CMS](cms-update.md) | `npm run cms:update` |
| [Prebuilt images](prebuilt-images.md) | `npm run images:push` |
| [Backups](backups.md) | Scheduled, off-site and encrypted backups, and restoring one |
| [Deployment checks](deployment-checks.md) | `doctor`, startup warnings, `/up` and `/health` |
