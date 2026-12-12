# Business rules

Each rule has an ID. The test that enforces it is named after the ID (`page_3_…`, `two_fa_4_…`), so
`grep -rn "page_3" tests/` finds the proof. Rules marked *(design)* describe how the code is built and are
checked in review instead of by a test; every other rule without a test is a bug in this document.

Run them all with `cargo test` (on Windows, `cargo test --target-dir target/test` while `npm run dev` is running).

## Roles and permissions

Roles are rows in the `roles` table, each with a set of permissions. Three are built in:

| Role | Permissions |
| --- | --- |
| `user` | None: public site and own account only |
| `editor` | `admin.access`, `pages.view`, `pages.create`, `pages.edit`, `pages.publish`, `pages.delete`, `posts.view`, `posts.create`, `posts.edit`, `posts.publish`, `posts.delete`, `media.manage` |
| `admin` | Every permission, always (`*`) |

The other core permissions are `users.manage`, `users.impersonate`, `roles.manage`, `menus.manage`, `settings.manage`, `audit.view` and `system.manage`; installed modules add their own (see [Users and security](users-and-security.md#roles-and-permissions)). Admins can add roles (for example a writer with `pages.create` and `pages.edit` but not `pages.publish`) at `/admin/roles`. Guests can read published pages, and register only while `REGISTRATION_ENABLED=true`.

- **ROLE-1** *(design)* Permissions are enforced on the server for every request. Hiding a button is never the check.
- **ROLE-2** A regular user gets `403` on every `/admin` route.
- **ROLE-3** An editor can reach page management, but gets `403` on every `/admin/users` route, including writes.
- **ROLE-4** Only admins can create users, change roles, suspend, or delete users.
- **ROLE-5** Roles are never taken from public input: sign-up always creates a `user`, even if the request sends `role`.
- **PERM-1** A role with `pages.create`/`pages.edit` but not `pages.publish` can save drafts but gets a validation error when it tries to publish.
- **PERM-2** Nobody can give a user a role with permissions they don't have themselves, or manage (edit, suspend, delete, reset 2FA for) a user unless they have strictly more permissions than that user, so two managers can't take over each other's accounts. Admins can manage everyone.
- **PERM-4** Someone who manages roles but isn't an admin can't edit built-in roles (every sign-up holds `user`) or their own role, can't edit a role with permissions they lack, and can't give any role a permission they don't hold.
- **PERM-5** Renaming a role's key moves its users to the new key, so nobody silently loses their role.
- **PERM-3** Built-in roles can't be deleted or have their key changed, the `admin` role always keeps every permission, and a role that's still assigned to someone can't be deleted.

## Accounts and authentication

- **AUTH-1** Guests visiting a protected page are redirected to `/login`, then back to that page after logging in.
- **AUTH-2** Wrong credentials get one generic message, whether or not the email exists.
- **AUTH-3** After 5 failed logins for the same email and IP within a minute, further attempts get `429`, even with the right password. On top of that, 30 failures for one account within an hour, from any number of addresses, lock that account's sign-in for the rest of the hour.
- **AUTH-4** Passwords need at least 12 characters, with upper case, lower case and a number.
- **AUTH-5** Emails are stored lower-case, and an email can belong to only one account.
- **AUTH-6** Changing your email, name or password requires your current password.
- **AUTH-7** Changing a password signs out every other session of that user.
- **AUTH-8** A suspended user can't log in, and any session they already have ends on their next request.
- **AUTH-9** With `REGISTRATION_ENABLED=false`, `/register` returns `404`. Admins can still create users.
- **AUTH-10** The forgot-password response is identical whether or not the email exists.
- **AUTH-11** With `REQUIRE_EMAIL_VERIFICATION` on (the default), a new account gets a signed link (valid 60 minutes, for that account and address only) and confirms it before the dashboard, API tokens or the admin panel; until then those redirect to `/verify-email` (JSON requests get `403`). Profile and password settings stay open, so a mistyped address can be fixed.
- **AUTH-12** Changing the email address clears its confirmation and sends a new link to the new address; the old address gets an email saying it changed.
- **AUTH-13** A new password (sign-up, change, reset, set by an admin) that appears in Have I Been Pwned is refused. Only the first five characters of its SHA-1 hash are sent; if the service can't be reached within 3 seconds the password is accepted.
- **SOCIAL-1** Only providers listed in `SOCIAL_PROVIDERS` (google, github, microsoft) are offered; others return `404`. Someone new signs up through a provider only if it shares a confirmed email address, and the account starts confirmed with a random password.
- **SOCIAL-2** A returning person is found by the provider's ID for them, even if their email changed there.
- **SOCIAL-3** A provider address that isn't confirmed never links or signs up. Linking to an existing account whose address was never confirmed takes it back for the address's owner: its password, remember token, two-factor, passkeys, linked accounts, sessions and API tokens go, then the address is marked confirmed. A password reset link used on such an account does the same (before setting the new password).
- **SOCIAL-4** Authenticator-app 2FA still applies; with registration off no account is created; cancelling at the provider goes back to the login page. Suspended accounts can't sign in.
- **LINK-1** With `MAGIC_LINKS_ENABLED` (the default), `/login/link` emails a link valid for 15 minutes. Opening it shows a button; pressing the button signs in and spends the link, so a mail scanner opening it changes nothing.
- **LINK-2** Unknown and suspended addresses get the same answer as real ones, and no email.
- **LINK-3** Authenticator-app 2FA still applies after the link.
- **LINK-4** A link to an account whose address was never confirmed takes it back, as a reset link does (AUTH-8): the password, passkeys, 2FA, linked accounts and sessions someone else set up are removed, and the address counts as confirmed.
- **PASSKEY-1** Settings → Passkeys needs a recent password confirmation and lists only your own passkeys, never their keys or IDs. At most 10 per account.
- **PASSKEY-2** The browser is asked for a resident passkey with user verification, for the `APP_URL` host; your other passkeys are excluded so a device isn't registered twice.
- **PASSKEY-3** A registration or sign-in answer is accepted only for a ceremony this session started (once, within 5 minutes), from the `APP_URL` origin, with a valid signature. A passkey sign-in skips the authenticator-app code (it is two factors already).
- **PASSKEY-4** You can rename and remove only your own passkeys (others get `404`).
- **PASSKEY-5** With an IP address as `APP_URL`, passkeys aren't offered and their endpoints return `404`.
- **GDPR-1** Anyone signed in can download what the CMS keeps about them as JSON (profile, sessions, passkey names, linked accounts, audit entries by or about them, pages written, media uploaded, and what each installed module keeps, under `modules`: API token names, contact messages from their address, comments, a newsletter subscription) after confirming their password. Password hashes, 2FA secrets, token hashes and passkey keys are never included.
- **GDPR-2** Anyone can delete their own account with their current password, and an admin can delete it for them; both do the same, in one transaction, so an error leaves everything as it was: each installed module, on or off, deletes what it keeps (contact messages from their address; their comments, with replies to them; their newsletter subscription; preview links they made), then their sessions on every device and the account go (passkeys, linked accounts and API tokens with it). Pages they wrote stay without an author and audit entries stay without naming them. The only admin can't delete themselves. Not available while impersonating.
- **GDPR-3** Data a module keeps by email address (contact messages, guest comments, a newsletter subscription) belongs to an account only once its address is confirmed: until then it's neither in that account's export nor deleted with it, since anyone can sign up with someone else's address. Modules match through `User::verified_email()`.
- **BOT-1** Sign-up has a hidden honeypot field and an encrypted timestamp. A request that fills the trap, has no valid timestamp, or arrives within 2 seconds of the form loading (or more than a day later) is refused.
- **BOT-2** A password-reset request that fails the same check gets the normal success message, but no email is sent.
- **BOT-3** With Turnstile keys set, sign-up and the contact form also need a token Cloudflare confirms. A missing or rejected token, or no answer from Cloudflare within 5 seconds, refuses the form. Without keys nothing is sent to Cloudflare.

## Sensitive actions (password confirmation)

- **SUDO-1** Changing another user's role, password or suspension, deleting a user, resetting their 2FA, signing in as them, changing roles and downloading or creating backups all need the password to have been confirmed recently. Otherwise the user is sent to `/confirm-password` (JSON requests get `423`), then back.
- **SUDO-2** A confirmation lasts three hours.
- **SUDO-3** A live-validation (Precognition) request never stands in for the password: without a recent confirmation it gets an empty answer and the action doesn't run.

## Sessions and devices

- **SESS-1** Users can see where they're signed in (device, IP, last activity). Real session IDs never reach the browser; each row carries a hash.
- **SESS-2** Users can sign out one other device, or every other device with their current password. Signing out a device also invalidates its "remember me" cookie.
- **SESS-3** Turning on 2FA signs out every other session and ends every "remember me" cookie, so whoever was already signed in elsewhere is locked out.

## Two-factor authentication (TOTP)

- **2FA-1** Any user can enable 2FA. Enabling requires the current password, and 2FA stays off until the user confirms a code from their app.
- **2FA-2** When 2FA is on, a correct password doesn't log you in. It starts a challenge that expires after 5 minutes.
- **2FA-3** The challenge accepts a 6-digit code from the current 30-second window, or one window either side to allow for clock drift.
- **2FA-4** Each code works once. Replaying a code that was already accepted fails, even inside its time window.
- **2FA-5** 8 single-use recovery codes are issued on confirmation. Using one removes it.
- **2FA-6** Challenge attempts are throttled: 5 failures lock that challenge for a minute.
- **2FA-7** Disabling 2FA or regenerating recovery codes requires the current password.
- **2FA-8** Secrets and recovery codes are stored encrypted and never appear in page props or JSON, except recovery codes shown once right after they're generated.
- **2FA-9** When `REQUIRE_STAFF_2FA=true` (the default), editors and admins without 2FA confirmed are sent to the 2FA setup page instead of the admin panel, unless they signed in with a passkey, which counts as both factors. Signing in to a passkey account with only the password still needs the authenticator app.
- **2FA-11** Besides 5 wrong codes a minute, an account allows 30 wrong codes a day; reaching that blocks further tries for the day and emails the owner that someone with their password is guessing.
- **2FA-12** A recovery code can be spent only once, even by simultaneous requests.
- **2FA-10** An admin can reset another user's 2FA, for example after a lost phone. Admins can't reset their own.

## Pages (content)

- **PAGE-1** A page has a title (≤255), a unique slug (≤255, `a-z0-9` and single dashes), an optional excerpt (≤500), a body (≤100,000) and a status of `draft` or `published`.
- **PAGE-2** Guests and regular users get `404` for a draft, the same as a page that doesn't exist.
- **PAGE-3** Editors and admins can preview drafts at the public URL.
- **PAGE-4** `published_at` is set the first time a page is published and kept on later edits. Moving back to draft clears it.
- **PAGE-5** The home page lists only published pages, newest first.
- **PAGE-6** Page bodies are Markdown, rendered to HTML on the server and passed through an allowlist sanitizer: scripts, event handlers, iframes, inline styles and `javascript:` URLs are removed, and links get `rel="noopener noreferrer nofollow"`. The only inputs kept are task-list checkboxes. Visitors get the rendered HTML, never the raw Markdown (which can hold comments the sanitizer drops) or the author.
- **PAGE-7** Deleting a user keeps their pages and sets the author to none.
- **PAGE-8** Deleting a page moves it to the trash: it disappears from the site and admin list at once, can be restored, and is deleted for good after 30 days.
- **PAGE-9** Every save keeps the previous version as a revision (the newest 50 are kept). Restoring a revision saves the current version first. Each translation keeps its own revisions the same way (newest 50 per language), shown under its tab and restored into that translation.
- **PAGE-12** Someone who can edit pages but not publish them edits drafts directly, but their changes to a published page (its text, a translation, or restoring a revision) wait as proposed changes, one set per page and language, and the live page stays as it is. Saving again replaces their waiting changes. Taking a live translation down needs publishing rights.
- **PAGE-13** Someone with `pages.publish` approves waiting changes, which puts them live and keeps the replaced version as a revision, or rejects them; the author can withdraw their own. Approval re-checks the slug, and a slug taken in the meantime leaves the changes waiting. Saving again replaces waiting changes under a new id, so an approval only ever publishes the version the publisher looked at: approving an older one gets `404`. Publishers see the queue on the overview, and pages with waiting changes are marked in the page list.
- **PAGE-14** What the public site builds from content (the home page list, a live page's rendered body and language links, the sitemap) is cached, and any change to a page or translation (edit, publish, unpublish, trash, translate, approve) shows on the next request. Staff previews of drafts are never cached.
- **SVC-7** Visitors can choose system, light or dark; the choice is remembered per browser and applied before the page paints, by a script that carries the CSP nonce.
- **SEO-2** Public pages carry a description, canonical URL and Open Graph/Twitter tags in the server-rendered HTML; drafts, account and sign-in pages are marked `noindex`. The document language matches the page's language.
- **SEO-3** Search engines get structured data (JSON-LD): the home page describes the site (`WebSite`, `Organization`), each live page an `Article` (headline, description, dates, publisher) with its breadcrumb trail. Drafts previewed by staff get none.
- **MEDIA-4** Images from the media library used in a page get a `srcset` of their thumbnail and large versions, their dimensions and lazy loading; other images get lazy loading.
- **IMAGE-1** `/img/{media}/w{width}.{avif|webp|ext}` makes a copy at one of the fixed widths, never upscaled, as one of the formats `IMAGE_FORMATS` offers (WebP by default) or the image's own format; any other width or format is a `404`.
- **IMAGE-2** Copies are made on the first request, kept on the media disk, and served as `immutable`.
- **IMAGE-3** `IMAGE_PROVIDER` hands resizing to an image service a module adds: imgproxy (signed with `IMGPROXY_KEY`/`IMGPROXY_SALT`), Cloudflare, imgix (signed with `IMGIX_TOKEN`) or Bunny Optimizer, from the image_providers module. URLs are built on the server, and the provider's origin joins the CSP. If a signed provider has no key, or the provider is unknown (or its module isn't installed), images are resized locally and a startup warning names the missing setting.
- **PAGE-15** The page editor previews Markdown exactly as the site renders it and can insert images from the media library; both are open to anyone who can write pages, and closed to everyone else.
- **PAGE-16** A publisher can schedule a page by giving it a publish time in the future. Until then it's hidden from visitors exactly like a draft (404, not in lists, menus, search, feeds or the sitemap) while staff can preview it; at that time it goes live by itself, and the site's caches refresh within a minute (`pages:publish-scheduled`, `SCHEDULE_PUBLISH`). Moving a live page's publish time to later takes it offline until then.
- **PAGE-18** Anyone who can create pages can duplicate one that isn't in the trash: the copy is a draft with the same text, parent, tags and translations, titled "… (copy)", with the first free slug (`about-copy`, `about-copy-2`…) in each language. It opens in the editor and is in the audit log.
- **PAGE-17** A page can sit under another page (8 levels at most); its address is its parents' slugs and its own (`/pages/about/team`), and translations use the parents' translated slugs where they exist. A page can't be put under itself or a page below it. Renaming or moving a page moves everything below it, and any earlier path redirects (`301`) to the current one. Live parents appear as a breadcrumb trail, on the page and in its structured data; a parent that isn't live is left out.
- **SVC-8** *(design)* Admin layouts stay mounted while pages change; navigating never rebuilds the sidebar or loses toasts.
- **SVC-6** *(design)* Only the public site is rendered on the server; the admin panel always renders in the browser. If the SSR server is unavailable, pages still work, rendered in the browser.
- **PAGE-10** A page is written in the default language (`APP_LOCALE`) at `/pages/{path}` and can have one translation per other language at `/{locale}/pages/{path}`. A translation is visible exactly when its page is: drafts and trashed pages return `404` in every language. Each version links to the others and carries `hreflang` tags, the sitemap lists every version, and the home page shows each page in the visitor's language when it has that translation.
- **PAGE-11** A translation's slug is unique within its language and site. Only staff who can edit the page can translate it, and only into supported languages other than the default.

- **TAG-1** Tag names are trimmed and their inner spaces collapsed; names with the same address (`Release notes`, `release  NOTES`) are one tag, and an existing tag keeps its name. A page has at most 10 tags, each up to 40 characters.
- **TAG-2** Saving a page with a list of tags sets exactly those tags; tags left out are removed from the page.
- **TAG-3** A live page shows its tags, each linking to `/tags/{slug}`, which lists that tag's live pages, newest first (50 at most).
- **TAG-4** A tag with no live pages has no page and no feed (`404`), so drafts don't leak through their tags. The sitemap lists the tags that have live pages.
- **FEED-1** `/feed.xml` and `/tags/{slug}/feed.xml` are Atom feeds of the 20 newest live pages (site-wide or under the tag); drafts, scheduled and trashed pages never appear. Public pages link the feed in their `<head>`.
- **FEED-2** Feed entries carry the page's HTML from the same sanitizer as the page itself.
- **BLOCK-1** ```` ```hero ````, ```` ```cta ```` and ```` ```gallery ```` fences in a page body render as blocks; their values are escaped, their links pass the page's URL check (no `javascript:`), and only the blocks' own classes survive sanitizing, also in raw HTML. Other fences stay code.

## Media, settings and SEO

- **MEDIA-1** Image uploads must decode as a JPEG, PNG, GIF or WebP no larger than 10 MB, 12,000 px a side and 40 megapixels in total (checked before decoding). They are re-encoded, which strips metadata such as GPS, and a 400 px thumbnail and 1,600 px large version are made. Anything else is refused.
- **MEDIA-5** The media library also takes documents: PDF, DOCX, XLSX, PPTX, ODT, ODS, CSV, TXT and ZIP, up to 10 MB. The content must match the extension (PDFs start with `%PDF-`, office files are ZIP archives, CSV and text are UTF-8 without control characters); HTML, SVG and anything else are refused. They're stored once under a URL-safe version of their name.
- **SET-1** Site name, tagline, contact email and footer text are edited in `/admin/settings` and take effect on the next request, with no deploy.
- **SEO-1** `/sitemap.xml` lists the home page and published pages only, never drafts or trashed pages. `robots.txt` points to it.

## Audit log

- **AUDIT-1** Sign-ins, failed sign-ins, lockouts, sign-outs, password and 2FA changes are recorded with the IP address and browser.
- **AUDIT-2** Admin changes (pages, users, roles, media, settings, sign in as, backups, jobs) are recorded with who did them.
- **AUDIT-3** Only roles with `audit.view` can read the log. Entries are deleted after a year.

## Content-Security-Policy reports

These come from the `csp_reports` module; without it (or with `CSP_REPORTS_ENABLED=false`) the policy asks for no reports.

- **CSP-1** Browsers report violations to `/csp-reports` in either format (`application/csp-report` from `report-uri`, `application/reports+json` from `report-to`), and the policy names that address. Other bodies are ignored.
- **CSP-2** A report keeps only the directive, the origin of what was blocked (or `inline`, `eval`, `data:`), and the page's path. No IP address, query string or browser details.
- **CSP-3** The same violation adds to one row's count, with first and last seen times. At most 1,000 distinct violations are kept: once full, new kinds are dropped and known ones still count.
- **CSP-4** The endpoint needs no session or CSRF token, refuses bodies over 32 KB, and allows 30 requests a minute per client.
- **CSP-5** Only roles with `csp_reports.view` see them (`/admin/csp-reports`). Reports not seen for 30 days are deleted by `csp-reports:prune`, scheduled with `cms:prune`.

## Sign in as a user (impersonation)

- **IMP-1** An admin with `users.manage` can sign in to the public site as a customer to see what they see. A banner shows it the whole time, and ending it signs back out without touching the customer's sessions or "remember me" cookies on their own devices. Only an impersonated session can end one (anyone else gets `404`, so customers never learn the admin URL). The hand-off token works once, for 60 seconds.
- **IMP-3** An impersonation ends on the next request once the admin who started it is suspended, deleted or loses the right to impersonate.
- **IMP-5** An impersonation ends by itself `IMPERSONATION_MINUTES` (60) after it started.
- **IMP-2** Staff (anyone with `admin.access`), suspended users and yourself can't be impersonated. While impersonating, account settings (password, email, 2FA, sessions, API tokens) are off limits.

## Operations

- **HTTP-1** Client IPs (audit log, per-IP rate limits) come from `X-Forwarded-For` only when the request arrives from a proxy listed in `TRUSTED_PROXIES`.
- **HEALTH-1** `/health` returns `404` unless `HEALTH_TOKEN` is set and sent as a bearer token.
- **HEALTH-2** With the token, it reports the database, cache, queue and media storage, and returns `503` if any check fails.
The API comes from the `api` module; it revokes tokens by listening for the core's `PasswordChanged` event.

- **API-1** Users can create personal API tokens on the site. A token is shown once and stored only as a SHA-256 hash; it can be revoked and can expire. Requests to `/api` authenticate with `Authorization: Bearer cms_…`.
- **API-2** Changing or resetting a password, or an admin setting a new one, revokes all of that user's API tokens.
- **API-3** API requests are limited per address (120 a minute) before the token is checked, so requests with bad tokens are limited too, and per token owner (60 a minute) after.
- **SYS-1** Only roles with `system.manage` can see failed jobs (and retry or discard them) and create or download database backups. Backups also run on a schedule and the newest `BACKUP_KEEP` (14) are kept. Backup names end in a random part, and the database password never appears on `pg_dump`'s or `pg_restore`'s command line.
- **SYS-2** `backup:restore` puts a backup back only after a yes (or `--force`), only for a backup of the same kind of database, and only after saving the current database as a new backup. A SQLite database still in use is left alone.
- **I18N-1** The interface language (site and admin) is the visitor's choice in this session, otherwise a signed-in user's saved language, otherwise the best match for their browser's `Accept-Language`, otherwise `APP_LOCALE`.
- **I18N-2** A visitor's language choice is remembered in their session, and unsupported languages are ignored.
- **I18N-3** Validation errors, notices and toasts written by the server reach the page in the visitor's language, including live (Precognition) validation, with field names translated.
- **I18N-4** *(design)* Framework validation messages are translated by matching them back to their English template, so `The email field is required.` becomes `メールアドレスを入力してください。` without the framework knowing about languages.
- **I18N-5** Choosing a language while signed in saves it to the account, so it applies on other devices. Choosing one while viewing the site as a customer doesn't change the customer's saved language.
- **I18N-6** Password reset email is written in the user's saved language, or the language of the page they requested it from.
- **I18N-7** The site and admin each receive only their own interface strings.
- **I18N-8** Audit log entries are stored in English and shown in the viewer's language (overview activity and audit log). Every description the app records has a Japanese pattern; when adding a new kind of entry, add it to `tests/audit_translations.rs` and `resources/lang/ja/server.json`.
- **I18N-9** Permission names in the roles editor are shown in the viewer's language; every permission has a Japanese name.

## Services

The same image runs as separate containers, chosen by `APP_ROLE`: `site` (public site and customer accounts) and `admin` (admin panel and staff sign-in). Tests use `all`.

- **SVC-1** The site service registers no `/admin` routes, and the admin service registers no public pages or sign-up. A route that isn't registered returns `404`, whatever the user's role.
- **SVC-2** Each service renders its own frontend bundle: Tailwind and the UI kit in `cms.ui.json` for the site (shadcn-vue by default), Nuxt UI for the admin. They share no JavaScript or CSS.
- **SVC-3** Outside debug mode, the site's content security policy allows no inline styles. Only the admin allows them, because Nuxt UI needs them.
- **SVC-5** Visitors aren't sent the admin panel's address; only staff are.
- **SVC-4** *(design)* Site and admin use different hostnames and session cookie names, so signing in to one doesn't sign you in to the other.

## Deployment

- **DEP-1** Uploads go to `MEDIA_DISK` and are served from `MEDIA_URL` when it's set; backups go to `BACKUP_DISK`, and only the newest `BACKUP_KEEP` stay there.
- **DEP-2** Outside debug mode, the content security policy also allows images and fonts from the `MEDIA_URL` and `ASSET_URL` origins. Uploaded media and hashed build assets are sent with `Cache-Control: public, max-age=31536000, immutable`; everything else without its own header gets `private, no-cache`, so no CDN or shared proxy keeps per-visitor pages.
- **DEP-3** Startup checks flag every setting that only works on a single server (an in-memory cache, file or in-memory sessions, a local media or backup disk) and backups stored in the public media bucket, and production logs them as warnings.
- **DEP-4** Each maintenance task runs at its `SCHEDULE_*` cron time (UTC), or never when set to `off`. *(design)* Every task runs on one runner only and never overlaps itself, so any number of schedulers may run.
- **DEP-5** *(design)* When the platform sets `PORT`, the app listens on it on every interface unless `SERVER_PORT`/`SERVER_HOST` say otherwise.

## Live updates

- **LIVE-1** Only staff (`admin.access`, with 2FA set up when `REQUIRE_STAFF_2FA` is on) may listen for content changes, and only people who may edit a page may join its editor channel. Members of an editor channel see each other's name and id, nothing else. Guests and unregistered channels are refused.
- **LIVE-2** Saving a page, or proposing a change to it, tells staff screens that content changed (with no data) and tells everyone else in that page's editor who saved it. The tab that saved isn't told.
- **LIVE-3** Browsers receive the WebSocket server's public address and key, never its secret. Without a WebSocket server, pages aren't live and nothing else changes. Outside debug mode, the content security policy allows connections to that address only.
- **LIVE-4** *(design)* The overview's counts and approval queue and the pages list (pages, trash count, waiting approvals) refresh by themselves while open.

## Contact form

These come from the `contact` module; the forms module requires it.

- **CONTACT-1** Anyone can send a message from `/contact` (name, email, 10 to 5,000 characters). It's kept for the admin inbox and, when Settings has a contact email, emailed there with the sender as the reply-to address. Five messages a minute per visitor.
- **CONTACT-2** Submissions with the hidden field filled in, or sent within two seconds of the form appearing, are refused, as are invalid fields; nothing is kept.
- **CONTACT-3** Only roles with `contact.read` (admins, and any role given it) can read and delete messages at `/admin/messages`; opening a message marks it read.

## Webhooks

- **HOOK-1** Webhook addresses must be `https://` and public: no credentials in the address, no `localhost`, single-label or `.internal` names, and no private, loopback, link-local, shared, reserved or documentation IPs (v4 or v6, including IPv4-mapped and NAT64).
- **HOOK-2** Deliveries are signed: `X-CMS-Signature: t=<unix seconds>,v1=<HMAC-SHA256 hex of "{t}.{body}">` with the webhook's secret, which is stored encrypted and shown only on its edit screen.
- **HOOK-3** Only roles with `settings.manage` see and manage webhooks; adding, changing, viewing the secret and removing need a confirmed password. Each change is in the audit log.
- **HOOK-4** Every active webhook is sent `page.created`, `page.updated` (page or translation), `page.deleted` and `page.went_live` events. Paused webhooks get nothing, including queued retries.
- **HOOK-5** A delivery that fails or answers other than 2xx is retried up to 6 attempts in all; the latest outcome is shown. An address that fails HOOK-1 at delivery time (changed behind the form's back) is never contacted and isn't retried. Names resolving only to internal addresses fail, and redirects aren't followed.

## Third-party scripts

- **CONSENT-1** Third-party script addresses follow HOOK-1, and the other origins a script sends data to must be bare `https://` origins on public hosts.
- **CONSENT-2** With no active scripts there is no consent banner and no optional cookie. Otherwise the site offers the active scripts by category (analytics, marketing), and loads none of them until the visitor agrees to its category; refusing, or never answering, loads nothing.
- **CONSENT-3** The content security policy lets in images and requests to the active scripts' origins and the origins they report to, and nothing else from them.
- **CONSENT-4** Each choice is recorded with a random visitor ID from the consent cookie, the categories agreed to, and the version of the script list: no account, IP address or browser details. The banner asks again whenever the list changes, and the footer's **Privacy choices** reopens it; withdrawing consent reloads the page so loaded scripts stop.
- **CONSENT-5** Only roles with `settings.manage` manage scripts; changes need a confirmed password, are in the audit log, and reach the site at once.

## Installable site

These come from the `web_app` module; without it (or with `WEB_APP_ENABLED=false`) the site is a plain website: no manifest, icons, worker or offline page.

- **PWA-1** The site's app icons (180, 192 and 512 pixels) are drawn from the first letter of the site name; no other icon addresses exist.
- **PWA-2** The site has a web app manifest (name and description from Settings, the default language, standalone display from `/`), so browsers offer to install it.
- **PWA-3** In production the site registers a service worker that fetches every page from the network and shows a script-free offline page when that fails. It keeps only that page and hashed build files, never pages, so nothing a signed-in visitor saw stays on the device. The policy allows workers from the site itself only.

## Modules

- **MOD-1** *(design)* A module listed in `cms.modules.json` that's missing, listed twice, or made for another CMS version (its `cms` range) fails the Rust and frontend builds with a message naming it.
- **MOD-2** A module can widen the content security policy only with `https://` origins for images, connections, fonts and frames; anything else is dropped and logged.
- **MOD-3** *(design)* Module props are only under `modules.<name>`, and a module's translations never replace the core's wording.

## Content types

- **TYPE-1** Content types and their fields are declared in code. Every field value is checked on the server against its type's schema (kind, length, single line, real date); a field the type doesn't declare is refused, never stored.
- **TYPE-2** Each type has its own view, create, edit, publish and delete permissions. Page permissions grant nothing on posts, and the reverse. Roles that held a page permission when types arrived got the matching post permission.
- **TYPE-3** Posts live at `/blog/{slug}` and `/blog` lists live posts, newest first. Drafts and scheduled posts are hidden from visitors. An item asked for under another type's address redirects (`301`) to its own.
- **TYPE-4** Live posts appear in the sitemap (with `/blog`), site search and the feed, at their own address.
- **TYPE-5** Creating, saving and trashing an item is recorded in the audit log. Someone who can't publish a type can save drafts of it but can't change a live item.
- **TYPE-6** Items of other types only go through their own screens (`/admin/content/<type>`): the pages screens answer `404` for them, so a role's page permissions can't edit, publish, copy or delete a post.
- **TYPE-7** Every field kind is checked, stored as typed JSON and shown on the site. Fields are kept in revisions and restored with them; text fields have their own copy in each translation, and the other kinds are shared.
- **TYPE-8** A group field holds at most its `max` entries, each checked field by field with errors under `fields.<group>.<entry>.<field>`. Blank entries are dropped, groups don't nest, and a translation replaces the whole list.
- **TYPE-9** A type defined in Admin → Content model belongs to the site it was defined on and works like a declared one there: its own list and editor, sidebar entry, address (`/{prefix}`, `/{prefix}/{slug}`, `/{locale}/{prefix}/{slug}`) and field checks. Other sites answer `404` for it and may define their own type with the same key.
- **TYPE-10** A definition only uses the CMS's field kinds, within fixed limits, and its key and address can't be the core's, a module's (switched on or not), another defined type's, a reserved path or a language code. Errors name the setting, as `fields.2.max` or `fields.4.fields.0.key`.
- **TYPE-11** A defined type's key never changes, its address only while it has no items, and it can only be removed once it has no items, trashed ones included. Adding, changing and removing one is recorded in the audit log.
- **TYPE-13** A global's values are checked like an item's fields, and every site page gets them as `globals.{key}.{field}`, shown as an item's fields are (Markdown as safe HTML, a choice by its label, a group as a list of entries).
- **TYPE-14** Each other language has its own copy of a global's text, long-text and Markdown fields, all optional; the rest is shared, an empty field shows the original's, and visitors get the language the site speaks to them in.
- **TYPE-15** Defining globals takes `content_model.manage` and filling them in `globals.edit`, for people and AI assistants alike. A global's key never changes, each site has its own, and adding, changing, filling in and removing one is recorded in the audit log.
- **TYPE-12** Defining types takes `content_model.manage`. Each defined type has its own view, create, edit, publish and delete permissions, which the roles editor lists; AI assistants define and remove types with the same permission and checks.

## Search

- **SEARCH-1** `/search` finds only live pages, never drafts or the trash, matching titles, excerpts and bodies regardless of case. Queries under two characters return nothing, and `%` and `_` match themselves.
- **SEARCH-2** Visitors search in their language: matching translations first, then pages matching in their original language, linked in the visitor's language when a translation exists.
- **SEARCH-3** Result snippets are plain text (no HTML from page bodies), and result pages are hidden from search engines. Text whose letters change length when lowercased (`İ`, `K`) never breaks a snippet.

## Fonts

- **FONT-1** Fonts are served from this site (or `ASSET_URL`), never from Google or another font service at runtime, and pages preload only the fonts in use. The font variables are set in a `<style>` trusted by the CSP's nonce, so the policy isn't loosened.
- **FONT-2** Admins choose the body font from the built families or the system font, and the heading font from the built families or the body font, under Settings → Fonts (the fonts module). Other values are refused, except the defaults (Inter and Lora), which are always accepted; a stored font that's no longer built reads as the default.
- **FONT-3** Without the fonts module, or with `FONTS_ENABLED=false`, pages link no fonts and use the visitor's system fonts. Upgrading keeps each site's chosen fonts.

## Menus

- **MENU-1** Only roles with `menus.manage` (admins, and any role given it) can change the main and footer menus at `/admin/menus`. Every change is in the audit log.
- **MENU-2** Visitors see each menu in order, with labels in their language. A link to a page points at the page's current address in the visitor's language and disappears while the page is a draft or trashed. With no main-menu items, the header shows a Home link.
- **MENU-4** A top-level menu item can have a submenu of items from the same menu, one level deep: an item in a submenu can't have one of its own, and an item with a submenu stays at the top. Moving an item to the other menu takes its submenu along; removing it removes the submenu.
- **MENU-5** A menu link can show an icon before its label. Only icons from the menus module's `content_icons.json` are accepted (the list the build bundles and the admin's picker offers); anything else is refused, and an empty choice removes the icon.
- **MENU-3** A menu link is a page that exists or a URL that's a path on the site, `http(s)` or `mailto`; `javascript:`, protocol-relative `//` links and anything else are refused. Links that leave the site, or open in a new tab, are plain links with `rel="noopener noreferrer"` for new tabs.

## Search engines and old links

- **SEO-1** Every public page's `<title>` (`Page · Site name`, or the site name on the home page) and description (the excerpt, else the site's tagline) are in the server's HTML, so crawlers and link previews see them without JavaScript. Drafts previewed by staff are marked `noindex`.
- **SEO-2** When a page's or translation's slug changes, by whatever route (saving, approving a change, restoring a revision), the old address answers with a permanent (`301`) redirect to the current one. Every earlier address points straight at the newest, a slug in use again serves its page, and redirects lead only to live pages: drafts and trashed pages stay `404`. A draft given a live page's old slug doesn't break that page's redirect: visitors still follow it, while staff previewing see the draft.

- **SEO-4** A page's search title, meta description and share image replace its title, excerpt and generated `/og/` card (the og_images module) in the head when set; empty ones fall back. Translations fall back to their own title and excerpt.
- **SEO-5** A page hidden from search engines is marked `noindex` and left out of the sitemap, and stays open to visitors.
- **SEO-6** The search title is at most 120 characters, the description at most 300, and the share image must be an image in the media library; the same rules hold for posts.
- **PREVIEW-1** Staff who may edit a page can make preview links to it lasting 1, 7 or 30 days, and revoke them; both are audited.
- **PREVIEW-2** A valid link shows the page as currently saved, to anyone, with a preview banner, `noindex` and `no-store`; it's never in the sitemap.
- **PREVIEW-3** Wrong, changed, expired and revoked tokens, and links to trashed pages, get a 404. A link shows only its own page, never other drafts.
- **CALENDAR-1** The calendar lists published items of the types the user may view, by publish day, filterable by type, with the most recently published ones.
- **CALENDAR-2** Only someone who may publish an item's type can move it, only while it's scheduled, and only to a future time; the move keeps a revision and is audited.

## Broken links

These come from the `link_checker` module.

- **LINKS-1** `links:check` (daily, or *Check now* under Admin → Broken links) checks every link in live pages and their translations; drafts aren't checked. Anchors, `mailto:`/`tel:` links and files are left alone. Links within the site are checked against what it serves: live pages and translations, posts, tags and the fixed routes; an old address that redirects to a live page counts as moved, not broken. Links to other sites are asked with `HEAD`, then `GET` when `HEAD` is refused, under a user agent naming the site, with a timeout, a few hosts at a time and a pause between requests to one host. Redirects are followed one hop at a time (5 at most), and no hop to a private, loopback or link-local address, or a name without a public address, is ever requested. The pages that use each link are kept.
- **LINKS-2** Links no live page uses any more are forgotten.
- **LINKS-3** Staff who can view pages see the broken and moved links with the pages that contain them, and can start a check; the overview shows how many are broken. Others get `403`.
- **LINKS-6** `links:check` is scheduled (`SCHEDULE_LINKS`, daily by default).
- **LINKS-7** With `LINK_CHECKER_ENABLED=false`, Admin → Broken links is a 404, the overview has no broken-links card and `links:check` isn't scheduled.

## AI assistants (MCP)

These come from the `mcp` module ([ai-assistants.md](ai-assistants.md)); without it (or with `MCP_ENABLED=false`) `/api/mcp`, the OAuth endpoints and Settings → AI assistants answer 404.

- **MCP-1** An assistant works as the person who connected it: it is offered only the tools that person's permissions allow, and nothing at all unless they're staff (`admin.access`). Each tool goes through the same checks, publishing rules and approvals as the admin, and what it changes is audited as that person's action, marked `"via": "AI assistant (<name>)"`.
- **MCP-2** A connection either reads or reads and changes. A read-only one is not offered, and can't call, tools that create, change or remove anything. The person chooses on the consent screen (reading only unless they tick "Allow changes") or when making a personal token.
- **MCP-3** Apps sign in with OAuth 2.1: the authorization-code grant with PKCE (S256 only), as public clients registered dynamically. A code works once, for 10 minutes, only for the app and redirect address it was issued to, and only with its verifier. Redirect addresses are `https`, `http` to the loopback address, or an app's own scheme, without a fragment, and must match a registered one exactly; otherwise the sign-in shows an error and doesn't redirect.
- **MCP-4** Access tokens last an hour; refresh tokens 30 days and work once: using one again ends the connection. Codes and refresh tokens are claimed atomically, so two requests at once can't both use one. Expired tokens and apps nobody connected are deleted by `mcp:prune`. Personal tokens expire after 1–365 days. Only SHA-256 hashes are stored, and a token is shown once.
- **MCP-5** Changing or resetting a password, or deleting the account, ends every connection. Tokens are refused while their owner is suspended or is staff who owes two-factor authentication, and once their connection is disconnected or expired.
- **MCP-6** People can only see and disconnect their own connections; making a personal token needs a recent password confirmation (sudo mode) and staff access.
- **MCP-7** A connection and its tokens work only on the site where it was made. Each connection may make 120 requests a minute to `/api/mcp`.

## Redirects and the 404 log

These come from the `redirects` module; without it (or with `REDIRECTS_ENABLED=false`) a 404 stays a 404 and isn't counted.

- **REDIR-1** Staff with `redirects.manage` add, edit and delete redirects from a path on the site to another path or to any `http(s)` address (only they can point the site at another one), permanent (`301`) or temporary (`302`), with an optional note. Each use is counted, with the time of the last. Adding, changing and removing them is in the audit log.
- **REDIR-2** A redirect applies only where nothing else answers: a live page at the same address wins. Paths are matched without their query string or trailing slash.
- **REDIR-3** A redirect can't start at the admin, sign-in, account or system paths, can't point at itself, and can't form a chain or a loop: its target may not be redirected, and no redirect may point at its source.
- **REDIR-4** Public `GET`s answering 404 are counted by path (no query string), with the first and last time seen; no address, browser or referrer is stored, bots and the admin aren't logged, at most 5,000 paths are kept, and paths not seen for 30 days are pruned by `redirects:prune`, scheduled with `cms:prune`. Each can be turned into a redirect, which clears it from the log, or dismissed.
- **REDIR-5** Renamed pages' old addresses (SEO-2) are listed beside the redirects, read-only.

## Plugins

These come from the `plugins` module ([guide](features/plugins.md)); without it (or with `PLUGINS_ENABLED=false`) Admin → Plugins is a `404` and no plugin applies.

- **PLUGIN-1** A package installs only if it's signed by a key in `PLUGINS_TRUSTED_KEYS` and its files match the signature, or `PLUGINS_ALLOW_UNSIGNED` is on and it has no signature. It holds only `plugin.json`, block templates and translations, and every part of `plugin.json` is checked: its id, permission keys and block kinds can't be the core's or a module's, links go to a path or an `https://` address, origins are `https://`, and unknown keys are refused.
- **PLUGIN-2** Staff with `plugins.install` upload, update and remove plugins, for every site; staff with `plugins.manage` see them, switch them on or off for the current site and change their settings there. All of it is in the audit log.
- **PLUGIN-3** An installed plugin is off on every site. While it's on for a site, its blocks render in that site's pages, its permissions can be granted, its sidebar links show to those holding their permission, and its origins are added to that site's security policy. Switching it or saving its settings refreshes the site's cached pages.
- **PLUGIN-4** A block template fills in the fence's lines and the plugin's settings, always escaped, and keeps or drops sections by whether a value is set; it can't loop, output raw HTML or include anything, and the result is sanitized like the rest of the page.
- **PLUGIN-5** Settings are checked like a module's when saved, by the form or an AI tool. An update that adds a permission, sidebar link or origin is switched off on every site until it's switched on again; removing a plugin removes its settings everywhere.
- **PLUGIN-6** Every process picks up a plugin switched on, off, changed or removed elsewhere within 5 seconds.
- **PLUGIN-7** A plugin's code is a WebAssembly component of `cms:plugin@1.x` (1.0.0 or 1.1.0) with no other imports, checked at upload. It runs only where `plugin.json` says (blocks without a template, draft checks, `/plugins/<id>/…`, its AI tools, hourly or daily runs) and uses only the capabilities the admin approved: its own records, published content, HTTPS requests to the hosts it lists. Anything else returns an error to the plugin.
- **PLUGIN-8** Every call runs in a fresh instance with a memory cap and a fuel and time budget; one that fails or runs out is logged and gives no answer (an empty block, no problems, a `503`), and the page around it still renders. Blocks and checks get no I/O.
- **PLUGIN-9** A plugin's pages never see cookies or credentials and may answer only JSON, plain text or CSV. Its AI tools need the permission each names. Removing a plugin deletes its code and records.
- **PLUGIN-10** A plugin's admin screens and cards are JSON the admin draws as text with its own components; no plugin HTML or script runs in the admin. A screen needs its permission, and its forms and buttons only reach the plugin's own screens.
- **PLUGIN-11** A plugin hears page events only with the `content` capability, from the queue after the change is saved, and never more than once per event.
- **PLUGIN-12** A plugin hears events about people only with the `people` capability, and never sees their address or account id: each person is a token tied to the plugin and the site, for 30 days.
- **PLUGIN-13** A plugin emails only with the `mail` capability, to the kinds of recipient it declared, through the email module (suppressions, send log, unsubscribe links), within its limits per site (200 an hour and 1,000 a day by default, 5 a day per recipient). A marketing template goes only to an audience of subscribers, a transactional one never does, and an address of its own choosing needs `mail-anyone`. It can't send while a block renders or a check runs, or from its pages and page sections. Every refusal is logged.
- **PLUGIN-14** A call a plugin puts off (`defer`) runs once, at most 30 days later, on the same site, and is dropped when the plugin is switched off there or removed, or with the account of a person its data names.

## Examples

- **EX-0** *(design)* The examples are a module (`modules/examples`): with it removed (`npm run module:remove examples`), the app builds and its tests pass without them. CI checks this.
- **EX-1** The example pages exist only when `EXAMPLES_ENABLED` is on: otherwise `/examples` and `/admin/examples/*` return `404` and the admin shows no Examples link. The admin examples are for staff only, like the rest of the admin.
- **EX-2** Example channels: only staff may listen on `examples` or join `examples.lobby` and `examples.chat`. Anything sent to the public `announcements` channel reaches every visitor of `/examples`.
- **EX-3** *(design)* The examples change nothing but their own data in the cache (the click counter and the chat's last 50 messages): the form example validates and saves nothing.
- **EX-4** A chat message (up to 500 characters) is kept in the room's history and reaches everyone else in the room at once; the sender's own tab isn't sent a copy. Typing indicators go browser to browser and are never stored.

## Admin safety

- **ADMIN-1** An admin can't remove their own admin role, suspend themselves, or delete themselves, so there's always at least one admin who can log in.
- **ADMIN-2** Setting a new password for another user signs that user out everywhere.
- **ADMIN-4** The admin's command palette (Ctrl+K / ⌘K) lists the screens the user may open, a few common actions, and pages whose title or slug matches what they type (`/admin/page-search`), which only people who may see the pages list can search; trashed pages aren't listed.
- **ADMIN-5** *(design)* Admin forms ask before leaving with unsaved changes, whether by a link, back/forward or closing the tab; saving resets that. Media uploads accept several files at once, dropped or chosen, each checked like a single upload.
- **ADMIN-3** *(design)* The first admin is created from the command line (`user:create-admin`), never through a web form.

## Editing locks

- **LOCK-1** Opening a page's or entry's editor claims a soft lock on it. Someone else who opens it sees who is editing and a read-only form, and can't save until they choose "Take over".
- **LOCK-2** Taking over tells the previous editor at once (`PageLockTaken` on the page's presence channel). Their form keeps its text so they can copy it, but it can't be saved until they take the lock back.
- **LOCK-3** The open editor renews its lock every 30 seconds while its user is active. A lock with no renewal for 90 seconds (the user left, closed the tab or was idle for 5 minutes) lapses and anyone may claim it. Leaving the editor lets go at once.
- **LOCK-4** A save carries the `updated_at` the form was loaded with. If the page was saved since, the save is refused with a validation error, so no one silently overwrites someone else's work.
- **LOCK-5** Only people who may edit the page can claim, renew or take over its lock, or join its presence channel.

## Sites

- **SITE-1** Each request belongs to one site: the admin panel to the site chosen with the switcher, everything else to the site whose host names include the request's host, or the default site. A single-site installation needs no setup.
- **SITE-2** Pages, entries, menu links and settings belong to one site. Another site's rows can't be listed, opened, changed or deleted, including by naming their ID in the URL; such requests get `404`.
- **SITE-3** New pages and menu links belong to the site they were created on.
- **SITE-4** *(for now)* Only admins switch sites; per-site roles are planned (docs/multi-site.md).

## Validation

- **VAL-1** *(design)* Each form's rules live in exactly one place: its Rust input struct.
- **VAL-2** Forms that opt in to live validation (Precognition) get errors only for the fields being validated, and nothing is saved during a live check.
- **VAL-3** Live validation also runs authorization, so a user who can't submit a form can't probe it either.
