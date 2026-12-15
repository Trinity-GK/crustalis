# Business rules

Each rule has an ID. The test that enforces it is named after the ID (`page_3_…`, `two_fa_4_…`), so
`grep -rn "page_3" tests/ modules/ src/` finds the proof (a module's tests are in `modules/<name>/tests/`, a few unit tests sit beside their code in `src/`). Rules marked *(design)* describe how the code is built and are
checked in review instead of by a test; every other rule without a test is a bug in this document.

Run them all with `cargo test` (on Windows, `cargo test --target-dir target/test` while `npm run dev` is running).

## Roles and permissions

Roles are rows in the `roles` table, each with a set of permissions. Three are built in:

| Role | Permissions |
| --- | --- |
| `user` | None: public site and own account only |
| `editor` | `admin.access`, `pages.view`, `pages.create`, `pages.edit`, `pages.publish`, `pages.delete`, `posts.view`, `posts.create`, `posts.edit`, `posts.publish`, `posts.delete`, `media.manage` |
| `admin` | Every permission, always (`*`) |

The other core permissions are `users.manage`, `users.impersonate`, `roles.manage`, `settings.manage`, `audit.view` and `system.manage`. The pages module adds `pages.*`, `posts.*`, `content_model.manage` and `globals.edit` (the keys they had in the core before 2.0), and other installed modules add their own (see [Users and security](users-and-security.md#roles-and-permissions)). Admins can add roles (for example a writer with `pages.create` and `pages.edit` but not `pages.publish`) at `/admin/roles`. Guests can read published pages, and register only while `REGISTRATION_ENABLED=true` and the accounts module is installed.

- **ROLE-1** *(design)* Permissions are enforced on the server for every request. Hiding a button is never the check.
- **ROLE-2** A regular user gets `403` on every `/admin` route.
- **ROLE-3** An editor can reach page management, but gets `403` on every `/admin/users` route, including writes.
- **ROLE-4** Only admins can create users, change roles, suspend, or delete users.
- **ROLE-5** Roles are never taken from public input: sign-up always creates a `user`, even if the request sends `role`.
- **PERM-1** A role with `pages.create`/`pages.edit` but not `pages.publish` can save drafts but gets a validation error when it tries to publish.
- **PERM-2** Nobody can give a user a role with permissions they don't have themselves, or manage (edit, suspend, delete, reset 2FA for) a user unless they have strictly more permissions than that user, so two managers can't take over each other's accounts. A manager's power is counted on the site they're working on, and the other person's on every site they have a role on, so a role for one site can't reach accounts that hold more elsewhere. Admins can manage everyone.
- **PERM-4** Someone who manages roles but isn't an admin can't edit built-in roles (every sign-up holds `user`) or their own role, can't edit a role with permissions they lack, and can't give any role a permission they don't hold.
- **PERM-5** Renaming a role's key moves its users, and the roles people hold for one site, to the new key, so nobody silently loses their role.
- **PERM-3** Built-in roles can't be deleted or have their key changed, the `admin` role always keeps every permission, and a role that's still assigned to someone, everywhere or for one site, can't be deleted.
- **ACCOUNTS-1** Signing up, resetting a forgotten password, the person's profile, password, sessions and "Your data" pages, Admin → Users and Admin → Roles, resetting someone's two-factor, their roles for each site and viewing the site as a customer are the accounts module's. It has no switch (`ACCOUNTS_ENABLED` means nothing): installed, it's on. Without it the kernel still signs people in (with two-factor, email verification and password confirmation) and keeps their roles and permissions, but nobody signs up, resets a password or manages accounts from the admin.
- **ACCOUNTS-2** The overview counts people; its tile and the activity entries about people and roles link to Admin → Users and Admin → Roles only for those with `users.manage` and `roles.manage`.
- **ACCOUNTS-3** Pages say whether the account pages are here (`accountPages`); without them the layouts drop the profile, password, sign-up and "Forgot password?" links, account links lead to two-factor setup, and `canRegister` is false whatever `REGISTRATION_ENABLED` says.

## Accounts and authentication

- **AUTH-1** Guests visiting a protected page are redirected to `/login`, then back to that page after logging in.
- **AUTH-2** Wrong credentials get one generic message, whether or not the email exists.
- **AUTH-3** After 5 failed logins for the same email and IP within a minute, further attempts get `429`, even with the right password. On top of that, 30 failures for one account within an hour, from any number of addresses, lock that account's sign-in for the rest of the hour.
- **AUTH-4** Passwords need at least 12 characters, with upper case, lower case and a number.
- **AUTH-5** Emails are stored lower-case, and an email can belong to only one account.
- **AUTH-6** Changing your email, name or password requires your current password.
- **AUTH-7** Changing a password signs out every other session of that user.
- **AUTH-8** A suspended user can't log in, and any session they already have ends on their next request. A password reset link used on an account whose address was never confirmed takes it back for the address's owner first (as SOCIAL-3 describes).
- **AUTH-9** With `REGISTRATION_ENABLED=false`, `/register` returns `404`. Admins can still create users.
- **AUTH-10** The forgot-password response is identical whether or not the email exists.
- **AUTH-11** With `REQUIRE_EMAIL_VERIFICATION` on (the default), a new account gets a signed link (valid 60 minutes, for that account and address only) and confirms it before the dashboard, API tokens or the admin panel; until then those redirect to `/verify-email` (JSON requests get `403`). Profile and password settings stay open, so a mistyped address can be fixed.
- **AUTH-12** Changing the email address clears its confirmation and sends a new link to the new address; the old address gets an email saying it changed.
- **AUTH-13** A new password (sign-up, change, reset, set by an admin) that appears in Have I Been Pwned is refused. Only the first five characters of its SHA-1 hash are sent; if the service can't be reached within 3 seconds the password is accepted.
- **AUTH-14** Every sign-in and two-factor try counts against the limits before it's checked, so tries sent at once can't slip in under them; a right password or code clears the count.
- **AUTH-15** Password reset and sign-in links point at the installation's own address, never the host the request named: the admin's (`ADMIN_URL`) when asked for on the admin, the site's otherwise. A process that serves both (`APP_ROLE=all`) uses the admin's only for a request on the admin's host.
- **AUTH-16** Public forms that email an address someone typed (reset and sign-in links, newsletter confirmations, event sign-ups, bookings) send at most 3 emails an hour to one address for each form, from every visitor together. Past that, reset, sign-in and newsletter forms answer as usual and send nothing; a new event sign-up or booking is asked to try again in an hour (test `auth_reset_emails_to_one_address_are_limited`).
- **SOCIAL-1** Only providers listed in `SOCIAL_PROVIDERS` (google, github, microsoft) are offered; others return `404`. Someone new signs up through a provider only if it shares a confirmed email address, and the account starts confirmed with a random password.
- **SOCIAL-2** A returning person is found by the provider's ID for them, even if their email changed there.
- **SOCIAL-3** A provider address that isn't confirmed never links or signs up. Linking to an existing account whose address was never confirmed takes it back for the address's owner: its password, remember token, two-factor, passkeys, linked accounts, sessions and API tokens go, then the address is marked confirmed. A password reset link used on such an account does the same (before setting the new password).
- **SOCIAL-4** Authenticator-app 2FA still applies; with registration off no account is created; cancelling at the provider goes back to the login page. Suspended accounts can't sign in.
- **LINK-1** With `MAGIC_LINKS_ENABLED` (the default), `/login/link` emails a link valid for 15 minutes. Opening it shows a button; pressing the button signs in and spends the link, so a mail scanner opening it changes nothing.
- **LINK-2** Unknown and suspended addresses get the same answer as real ones, and no email.
- **LINK-3** Authenticator-app 2FA still applies after the link.
- **LINK-4** A link to an account whose address was never confirmed takes it back, as a reset link does (AUTH-8): the password, passkeys, 2FA, linked accounts and sessions someone else set up are removed, and the address counts as confirmed.
- **LINK-5** An email sign-in link belongs to the address it was sent to: once the account's email changes, it signs no one in.
- **PASSKEY-1** Settings → Passkeys needs a recent password confirmation and lists only your own passkeys, never their keys or IDs. At most 10 per account.
- **PASSKEY-2** The browser is asked for a resident passkey with user verification, for the `APP_URL` host; your other passkeys are excluded so a device isn't registered twice.
- **PASSKEY-3** A registration or sign-in answer is accepted only for a ceremony this session started (once, within 5 minutes), from the `APP_URL` origin, with a valid signature. A passkey sign-in skips the authenticator-app code (it is two factors already).
- **PASSKEY-4** You can rename and remove only your own passkeys (others get `404`).
- **PASSKEY-5** With an IP address as `APP_URL`, passkeys aren't offered and their endpoints return `404`.
- **PASSKEY-6** Staff whose second factor is a passkey, signed in with only their password, sign in with the passkey before they set up an authenticator app, add a passkey or make an AI assistant token: the password alone never adds a second factor.
- **GDPR-1** Anyone signed in can download what the CMS keeps about them as JSON (profile, sessions, passkey names, linked accounts, audit entries by or about them, pages written, media uploaded, and what each installed module keeps, under `modules`: API token names, contact messages from their address, comments, a newsletter subscription) after confirming their password. Password hashes, 2FA secrets, token hashes and passkey keys are never included.
- **GDPR-2** Anyone can delete their own account with their current password, and an admin can delete it for them; both do the same, in one transaction, so an error leaves everything as it was: each installed module, on or off, deletes what it keeps (contact messages from their address; their comments, with replies to them; their newsletter subscription; preview links they made), then their sessions on every device and the account go (passkeys, linked accounts and API tokens with it). Pages they wrote stay without an author and audit entries stay without naming them. The only admin can't delete themselves. Not available while impersonating.
- **GDPR-3** Data a module keeps by email address (contact messages, guest comments, a newsletter subscription) belongs to an account only once its address is confirmed: until then it's neither in that account's export nor deleted with it, since anyone can sign up with someone else's address. Modules match through `User::verified_email()`.
- **GDPR-4** The export includes what others (staff) did to someone's account, but not those people's IP address or browser.
- **BOT-1** Sign-up has a hidden honeypot field and an encrypted timestamp. A request that fills the trap, has no valid timestamp, or arrives within 2 seconds of the form loading (or more than a day later) is refused.
- **BOT-2** A password-reset request that fails the same check gets the normal success message, but no email is sent.
- **BOT-3** With Turnstile keys set, sign-up and the contact form also need a token Cloudflare confirms. A missing or rejected token, or no answer from Cloudflare within 5 seconds, refuses the form. Without keys nothing is sent to Cloudflare.

## Sensitive actions (password confirmation)

- **SUDO-1** Changing another user's role, password or suspension, deleting a user, resetting their 2FA, signing in as them, changing roles and downloading or creating backups all need the password to have been confirmed recently. Otherwise the user is sent to `/confirm-password` (JSON requests get `423`), then back.
- **SUDO-2** A confirmation lasts three hours.
- **SUDO-3** A live-validation (Precognition) request never stands in for the password: without a recent confirmation it gets an empty answer and the action doesn't run.
- **SUDO-4** The forms that ask for the current password (confirming it, profile, password, two-factor, deleting the account, signing out other devices) share a limit of 30 an hour per person, on top of each one's own.
- **SUDO-5** The screens whose saving asks for the password ask when they open instead (users, roles, sites, the email provider, bounce settings, third-party scripts, new webhooks, System and Your data), so nothing typed is lost on the way to the confirmation, and downloads behind it (backups, the data export) aren't interrupted.

## Sessions and devices

- **SESS-1** Users can see where they're signed in (device, IP, last activity). Real session IDs never reach the browser; each row carries a hash.
- **SESS-2** Users can sign out one other device, or every other device with their current password. Signing out a device also invalidates its "remember me" cookie.
- **SESS-3** Turning on 2FA signs out every other session and ends every "remember me" cookie, so whoever was already signed in elsewhere is locked out.
- **SESS-4** Changing the password, signing out other devices and turning on 2FA also revoke the person's API tokens and AI assistant connections (`SignedOutElsewhere`).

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
- **PAGE-14** What the public site builds from content (the home page list, a live page's rendered body and language links, the sitemap) is cached, and any change to a page or translation (edit, publish, unpublish, trash, translate, approve) shows on the next request. Staff previews of drafts are never cached. A deploy shows at once too: nothing an earlier build cached is served (test `content_cache_1`).
- **SVC-7** Visitors can choose system, light or dark; the choice is remembered per browser and applied before the page paints, by a script that carries the CSP nonce.
- **SEO-3** Search engines get structured data (JSON-LD): the home page describes the site (`WebSite`, `Organization`), each live page an `Article` (headline, description, dates, publisher) with its breadcrumb trail. Drafts previewed by staff get none.
- **MEDIA-4** Images from the media library used in a page get a `srcset` of their thumbnail and large versions, their dimensions and lazy loading; other images get lazy loading.
- **IMAGE-1** `/img/{directory}/w{width}.{avif|webp|ext}` makes a copy at one of the fixed widths, never upscaled, as one of the formats `IMAGE_FORMATS` offers (WebP by default) or the image's own format; any other width or format is a `404`.
- **IMAGE-2** Copies are made on the first request, kept on the media disk, and served as `immutable`.
- **IMAGE-7** An image is named in `/img` by its upload's directory, which can't be guessed, so nobody can walk to images that aren't published anywhere (a member's pictures waiting for review, images for a page not yet live). Images uploaded before 2.3.2 also answer on their old `/img/{id}/…` address; newer ones don't.
- **IMAGE-3** `IMAGE_PROVIDER` hands resizing to an image service a module adds: imgproxy (signed with `IMGPROXY_KEY`/`IMGPROXY_SALT`), Cloudflare, imgix (signed with `IMGIX_TOKEN`) or Bunny Optimizer, from the image_providers module. URLs are built on the server, and the provider's origin joins the CSP. If a signed provider has no key, or the provider is unknown (or its module isn't installed), images are resized locally and a startup warning names the missing setting.
- **PAGE-15** The page editor previews Markdown exactly as the site renders it, can insert images from the media library, and lists the blocks the visual editor offers, each with its form (`/admin/block-types`). All three are open to anyone who can write pages, and closed to everyone else.
- **PAGE-16** A publisher can schedule a page by giving it a publish time in the future. Until then it's hidden from visitors exactly like a draft (404, not in lists, menus, search, feeds or the sitemap) while staff can preview it; at that time it goes live by itself, and the site's caches refresh within a minute (`pages:publish-scheduled`, `SCHEDULE_PUBLISH`). Moving a live page's publish time to later takes it offline until then.
- **PAGE-18** Anyone who can create pages can duplicate one that isn't in the trash: the copy is a draft with the same text, parent, tags and translations, titled "… (copy)", with the first free slug (`about-copy`, `about-copy-2`…) in each language. It opens in the editor and is in the audit log.
- **PAGE-17** A page can sit under another page (8 levels at most); its address is its parents' slugs and its own (`/pages/about/team`), and translations use the parents' translated slugs where they exist. A page can't be put under itself or a page below it. Renaming or moving a page moves everything below it, and any earlier path redirects (`301`) to the current one. Live parents appear as a breadcrumb trail, on the page and in its structured data; a parent that isn't live is left out.
- **SVC-8** *(design)* Admin layouts stay mounted while pages change; navigating never rebuilds the sidebar or loses toasts.
- **SVC-6** *(design)* Only the public site is rendered on the server; the admin panel always renders in the browser. If the SSR server is unavailable, pages still work, rendered in the browser.
- **PAGE-10** A page is written in the default language (`APP_LOCALE`) at `/pages/{path}` and can have one translation per other language at `/{locale}/pages/{path}`. A translation is visible exactly when its page is: drafts and trashed pages return `404` in every language. Each version links to the others and carries `hreflang` tags, the sitemap lists every version, and the home page shows each page in the visitor's language when it has that translation.
- **PAGE-11** A translation's slug is unique within its language and site. Only staff who can edit the page can translate it, and only into supported languages other than the default.
- **PAGE-19** An item's address with the default language's code in front (`/en/pages/about`) redirects (`301`) to its address without it, for every content type; a first part that names no language is a `404`.
- **PAGE-20** The editor suggests a slug for each title from the server, by the site's slug rules: accented Latin letters spelled out (`Crème` → `creme`), full-width letters and digits made plain, other scripts left out. A title with nothing left gets the fallback, the type and eight random letters (`post-k3x9q2ab`), marked as one so the editor keeps the fallback it already shows. Only staff who can list pages may ask, 240 times a minute.
- **PAGE-21** The page tables' migrations are the pages module's, under the names they always had. The page parts of five kernel migrations became the module's own migrations named right after them, which do nothing where the table or column is already there, so upgrading from 1.x never makes a page table twice.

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
- **MEDIA-6** The media library is the media module's. Admin → Media, uploads, folders, framing and prepared sizes need `media.manage`; the page editors' file picker (`/admin/media-library`) needs `pages.edit` or `pages.create` instead, and only browses.
- **MEDIA-7** The overview counts the library's files; its tile and the activity entries about files and folders link to Admin → Media only for those with `media.manage`.
- **MEDIA-8** A person's data export lists the files they uploaded (name, address, date) under `modules.media.uploaded`.
- **MEDIA-9** AI assistants list files (`media_list`, with search and a missing-alt filter) and edit an image's alt text (at most 255 characters) and caption (at most 1,000), only with `media.manage`; each edit is in the audit log.
- **MEDIA-10** Upgrading to 2.0, the media migrations taken from the kernel (`create_media_table`, `media_and_folders_per_site`) do nothing where the kernel's older versions already made those tables and columns, and keep every file.
- **SET-1** Site name, tagline, contact email and footer text are edited in `/admin/settings` and take effect on the next request, with no deploy.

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

## Insights

These come from the `insights` module; without it (or with `INSIGHTS_ENABLED=false`) nothing is counted and `/metrics` doesn't exist.

- **INSIGHTS-1** A request is counted by its method and route pattern, never its path, query string, visitor address or user. Requests no route matched aren't counted (test `insights_1`).
- **INSIGHTS-2** A query taking at least `INSIGHTS_SLOW_QUERY_MS` keeps its SQL with literals replaced by `?`, never the bound values. The module's own writes aren't counted (test `insights_2`).
- **INSIGHTS-3** Only roles with `insights.view` see Admin → System → Insights and Log (test `insights_3`).
- **INSIGHTS-4** Server errors (status 500 and up) are grouped by type and place with emails, tokens and secrets scrubbed from the message; other outcomes aren't errors. Resolving one deletes it, and the audit log records who did (tests `insights_5`, `insights_6`).
- **INSIGHTS-5** A scheduled task keeps its run and failure counts and its latest status and error; when a task that was passing fails, holders of `insights.view` get a notice (tests `insights_7`, `insights_13`).
- **INSIGHTS-6** `/metrics` needs the `/health` token or an address in `HEALTH_ALLOWED_IPS`, and answers 404 when neither is set (tests `insights_8`, `insights_9`).
- **INSIGHTS-7** Counts and errors older than `INSIGHTS_KEEP_DAYS` are deleted by `insights:prune`, scheduled with `cms:prune` (test `insights_10`).
- **INSIGHTS-8** The log page only opens files named for a date in the log folder (test `insights_11`).

## Sign in as a user (impersonation)

- **IMP-1** An admin with `users.manage` can sign in to the public site as a customer to see what they see. A banner shows it the whole time, and ending it signs back out without touching the customer's sessions or "remember me" cookies on their own devices. Only an impersonated session can end one (anyone else gets `404`, so customers never learn the admin URL). The hand-off token works once, for 60 seconds.
- **IMP-3** An impersonation ends on the next request once the admin who started it is suspended, deleted or loses the right to impersonate.
- **IMP-5** An impersonation ends by itself `IMPERSONATION_MINUTES` (60) after it started.
- **IMP-6** Signing out while viewing the site as a customer ends the impersonation (and records it), without signing the customer out on their own devices.
- **IMP-2** Staff (anyone with `admin.access`), suspended users and yourself can't be impersonated. While impersonating, account settings (password, email, 2FA, sessions, API tokens) are off limits.

## Operations

- **HTTP-1** Client IPs (audit log, per-IP rate limits) come from `X-Forwarded-For` only when the request arrives from a proxy listed in `TRUSTED_PROXIES`.
- **HEALTH-1** `/health` returns `404` unless `HEALTH_TOKEN` is set and sent as a bearer token.
- **HEALTH-2** With the token, it reports the database, cache, queue and media storage, and returns `503` if any check fails.
## API tokens

The API comes from the `api` module; it revokes tokens by listening for the core's `SignedOutElsewhere` event.

- **API-1** Users can create personal API tokens on the site. A token is shown once and stored only as a SHA-256 hash; it can be revoked and can expire. Requests to `/api` authenticate with `Authorization: Bearer cms_…`. Staff who still owe their second factor (signed in with the password alone, with a passkey to use or none set up) can't make one (`403`), and their existing tokens are refused until they give it; an integration's account is exempt (test `passkey_8`).
- **API-2** Changing or resetting a password, or an admin setting a new one, revokes all of that user's API tokens.
- **API-3** API requests are limited per address (120 a minute) before the token is checked, so requests with bad tokens are limited too, and per token owner (60 a minute) after.
- **API-4** API errors are problem details (RFC 9457, `application/problem+json`) with `type`, `title`, `status`, and `detail` when there's more to say (such as the scope a token lacks); `401` comes with `WWW-Authenticate: Bearer`. Successful answers are untouched.
- **API-5** The API writes nothing until staff turn writing on under Admin → Settings → API, per site and per resource. Until then, and for roles staff didn't choose, write scopes aren't offered when making a token. A token that can write must expire, within the site's limit (90 days unless staff choose otherwise, at most 365).
- **API-6** Only staff with `api.manage` see Admin → Settings → API; it asks for the password within the last three hours as it opens, refuses resources and roles that don't exist, and is audit-logged. Turning writing off stops every write at once and keeps the settings and tokens. The most tokens a person may have is per site (10 unless staff choose otherwise).
- **API-7** Staff with `api.manage` see every token that works on their site (owner, scopes, last use, expiry, never the token) and can revoke any of them, after confirming their password; a token for another site is `404` to them. Revoking is audit-logged.
- **API-8** A request may use a scope only while the token holds it, the owner still holds the scope's permission on the site, and, for a write, the site lets the API write to its resource and the owner's role is still one that may write. The `*` that tokens could hold before 2.1 covers read scopes only.
- **API-9** A token works only on the site it was made on, and is `401` on others. Tokens made before 2.1 work on every site until they're revoked.
- **API-10** `GET /api/v1/content/{type}` lists a type's items on this site, not in the trash, newest first, at most 100 at a time, with an opaque `next_cursor` (`null` after the last). An item read alone comes with an `ETag`, its version; `If-None-Match` with it gets `304`. An unknown type, an item of another type, one in the trash or of another site is `404`. Reading needs `pages:read` and the type's view permission.
- **API-11** Writes through the API run the AI assistant's content tools' code, so they get the editor's checks, approvals, locks, audit entries and webhooks. Each audit entry says `"via": "API (<token name>)"`. A new item is a draft unless the body says `published`, which needs `pages:publish`; it's answered `201` with `Location` and `ETag`.
- **API-12** A `POST` with an `Idempotency-Key` runs once per token and key: a retry within 24 hours gets the first answer with `Idempotent-Replayed: true`, the same key with another body is `422`, and one sent while the first runs is `409`. A failed request keeps nothing, and a claim unanswered for 5 minutes is let go. `api:prune` deletes keys a day old.
- **API-13** A `PATCH` needs `If-Match` (`428` without), and gets `412` when the item was saved after that version, or `409` with the holder's name while someone holds its editing lock. `If-Match: *` skips the version check, not the lock.
- **API-14** A token without `pages:publish` never changes what visitors see: changing `status` needs it (`403`), its changes to a live page and translations of one are sent for approval even when its owner could publish them, and live items of types without approvals can't be changed with it.
- **API-15** A refused write changes nothing and says why: writing off for the site, a scope the token lacks, a permission the owner's role lacks (each `403` with its own `detail`), or a rule in the content (an approval, a lock, a stale version).
- **API-16** `PUT …/translations/{locale}` creates a translation without `If-Match`, and replaces one only with that translation's version (or `*`): otherwise `412`. A language the site doesn't have is `404`.
- **API-17** `DELETE` moves an item to the trash (`pages:delete`); with `If-Match`, only if it's unchanged since. JSON bodies over 1 MB are `413`.
- **API-18** `POST /api/v1/media` (`media:write`, the owner holding `media.manage`, staff letting the API write `media`) adds a file through the media library's own upload: the same types and size, images saved again without metadata, an audit entry naming the token. A file the library refuses is `422` on `file` and keeps nothing; an `Idempotency-Key` retry adds nothing.
- **API-19** While the comments module is on, `GET /api/v1/comments` and `PATCH /api/v1/comments/{id}` (`comments:moderate`, the owner holding `comments.moderate`, staff letting the API write `comments`) list and moderate this site's comments with the comments module's own code and audit entries. A comment on another site's page is `404`; with the module off, both are `404` and the scope isn't offered.
- **API-20** Staff with `api.manage` register apps for their site under Admin → Settings → API: a name, redirect addresses (as for any OAuth app: `https`, `http` to the loopback address or the app's own scheme, without a fragment) and the scopes it may ask for. Each registration, change and removal is audited and asks for the password.
- **API-21** People connect a registered app on the oauth module's consent screen. They're offered only the scopes the app may ask for that they could put on a token of their own (API-5): reading comes with the connection, writing only when ticked. Its access token then works on the API as them, under the same checks as a token (API-6), audited `"via": "API (<app>)"`; its `Idempotency-Key`s belong to the connection.
- **API-22** Only apps staff registered on this site use the API. An app that registered itself, or one registered on another site, is refused on the consent screen, and its tokens get `401` here.
- **API-23** Taking a scope off an app stops it on every connection at once. Staff can disconnect everyone from an app, keeping it registered, or remove it, which disconnects everyone.
- **API-24** People see the apps they connected under Settings → API tokens and disconnect them; nobody else can. A new password, signing out other devices or turning on two-factor disconnects them all.
- **API-25** Staff with `api.manage` make integrations for their site under Admin → Settings → API: a service account with a role on that site (never Administrator, never one that may do more than they can) and one token that must expire, holding only scopes its role could put on a token of its own (API-5). The token is shown once. Each change is audited and asks for the password; integrations aren't in the list of people's tokens.
- **API-26** A service account never has a session: signing in with a password, a link, a passkey or a linked account is refused, a session it somehow has is ended, it can't be impersonated, and staff notices don't go to it.
- **API-27** An integration's token works only from the addresses and ranges staff list (IPv4 and IPv6, an IPv4 address seen as IPv6 included), or from anywhere when they list none.
- **API-28** What an integration may do follows its role on every request, as for people (API-6): its writes are audited as its account, `"via": "API (<integration>)"`, and a role that loses a permission or the right to write takes it from the integration at once.
- **API-29** Rotating an integration's token makes a new one with a new expiry and stops the old one at once. Removing an integration stops its token and suspends its account, which the audit log keeps.
- **API-30** A write that comes with an `Origin` header is refused unless the origin is the site's own or one staff list under Admin → Settings → API (`https`, or `http` for local names; no path or wildcard). Writes without one (servers, native apps) and reads from any origin are unaffected.
- **API-31** Each token, integration or app connection may make only so many writes a minute (30 by default), and the site only so many from all of them together (300 by default); a write over either gets `429` with `Retry-After`, and a token over its own limit doesn't use up the site's. Reads aren't counted by these limits.
- **API-32** Every audit entry made through the API records its token or app (`source`, such as `api_token:12`), and Admin → Settings → API lists the latest 50, for all or for one token or app. Staff's own changes in the admin aren't in that list.
- **SYS-1** Only roles with `system.manage` can see failed jobs (and retry or discard them) and create or download database backups. Backups also run on a schedule and the newest `BACKUP_KEEP` (14) are kept. Backup names end in a random part, and the database password never appears on `pg_dump`'s or `pg_restore`'s command line.
- **SYS-2** `backup:restore` puts a backup back only after a yes (or `--force`), only for a backup of the same kind of database, and only after saving the current database as a new backup. A SQLite database still in use is left alone.
- **SYS-3** Once a day (`SCHEDULE_UPDATE_CHECK`) the installation asks the CMS's release list for the newest release, sending nothing but the CMS version. When it's newer than the running version, Admin → System says so with its release notes and how to update, the overview shows it to staff who can manage the system on every site (nobody else), and staff with `system.manage` get one notice per release. **Check now** asks at once; a failed check says why and changes nothing else.
- **I18N-1** The interface language (site and admin) is the visitor's choice in this session, otherwise a signed-in user's saved language, otherwise the best match for their browser's `Accept-Language`, otherwise `APP_LOCALE`.
- **I18N-2** A visitor's language choice is remembered in their session, and unsupported languages are ignored.
- **I18N-3** Validation errors, notices and toasts written by the server reach the page in the visitor's language, including live (Precognition) validation, with field names translated.
- **I18N-4** *(design)* Framework validation messages are translated by matching them back to their English template, so `The email field is required.` becomes `メールアドレスを入力してください。` without the framework knowing about languages.
- **I18N-5** Choosing a language while signed in saves it to the account, so it applies on other devices. Choosing one while viewing the site as a customer doesn't change the customer's saved language.
- **I18N-6** Password reset email is written in the user's saved language, or the language of the page they requested it from.
- **I18N-7** The site and admin each receive only their own interface strings.
- **I18N-8** Audit log entries are stored in English and shown in the viewer's language (overview activity and audit log). Every description the app records has a Japanese pattern; when adding a new kind of entry, add it to `tests/kernel/audit_translations.rs` and `resources/lang/ja/server.json`.
- **I18N-9** Permission names in the roles editor are shown in the viewer's language; every permission has a Japanese name.

## Services

The same image runs as separate containers, chosen by `APP_ROLE`: `site` (public site and customer accounts) and `admin` (admin panel and staff sign-in). Tests use `all`.

- **SVC-1** The site service registers no `/admin` routes, and the admin service registers no public pages or sign-up. A route that isn't registered returns `404`, whatever the user's role.
- **SVC-2** Each service renders its own frontend bundle: Tailwind and the UI kit in `cms.ui.json` for the site (shadcn-vue by default), Nuxt UI for the admin. They share no JavaScript or CSS.
- **SVC-3** Outside debug mode, the site's content security policy allows no inline styles. Only the admin allows them, because Nuxt UI needs them.
- **SVC-5** Visitors aren't sent the admin panel's address; only staff are.
- **SVC-6** The admin panel (the overview, settings, email delivery, sites, the audit log, the system and modules screens) is the admin module's, and every module's admin screens register only with it. Without it the admin service (`APP_ROLE=admin`) refuses to start unless a custom admin replaces it (docs/custom-admin.md), and a service that serves both answers `404` under `/admin`, links nobody there, and renders every page with the site's bundle.
- **SVC-4** *(design)* Site and admin use different hostnames and session cookie names, so signing in to one doesn't sign you in to the other.

## Deployment

- **DEP-1** Uploads go to `MEDIA_DISK` and are served from `MEDIA_URL` when it's set; backups go to `BACKUP_DISK`, and only the newest `BACKUP_KEEP` stay there.
- **DEP-2** Outside debug mode, the content security policy also allows images and fonts from the `MEDIA_URL` and `ASSET_URL` origins. Uploaded media and hashed build assets are sent with `Cache-Control: public, max-age=31536000, immutable`; everything else without its own header gets `private, no-cache`, so no CDN or shared proxy keeps per-visitor pages.
- **DEP-3** Startup checks flag every setting that only works on a single server (an in-memory cache, file or in-memory sessions, a local media or backup disk) and backups stored in the public media bucket, and production logs them as warnings.
- **DEP-4** Each maintenance task runs at its `SCHEDULE_*` cron time (UTC), or never when set to `off`. *(design)* Every task runs on one runner only and never overlaps itself, so any number of schedulers may run.
- **DEP-5** *(design)* When the platform sets `PORT`, the app listens on it on every interface unless `SERVER_PORT`/`SERVER_HOST` say otherwise.
- **DEP-6** `APP_DEBUG=true` in production is flagged at startup and by `cms:doctor`: it shows stack traces and sends pages without their Content-Security-Policy.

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

## Forms

These come from the `forms` module ([guide](features/forms.md)), which sends its submissions to the contact module's inbox; without it (or with `FORMS_ENABLED=false`) `/forms/…` and Admin → Forms are a `404`.

- **FORMS-1** Staff with `forms.manage` create, edit and delete forms, and each change is in the audit log. Field keys are made from their labels, choice options are trimmed and empty ones dropped, and notification addresses are stored lower-case.
- **FORMS-2** A form needs a slug unused on its site and at least one field. Each field needs a label and a known kind (text, long text, email, number, choice, checkbox), a choice needs options, and notification addresses must be valid.
- **FORMS-3** Only staff with `forms.manage` (admins, and any role given it) reach forms; editors and customers get `403`, guests are sent to sign in.
- **FORMS-4** A ```` ```form ```` block links a page to its form at `/forms/<slug>`. Its text is escaped and nothing else gets through.
- **FORMS-5** Anyone can send a form at `/forms/<slug>` (a missing one is a `404`). The answers are kept in the inbox with their labels and the form's name, and emailed to each notification address.
- **FORMS-6** Answers are checked against the fields: required ones, email addresses, choices from the options, numbers, and length (5,000 characters at most for long text). Nothing is kept when one fails.
- **FORMS-7** Submissions with the hidden field filled in, or sent too fast, are refused, and so are ones without a token Cloudflare confirms when Turnstile is set up (BOT-3). Nothing is kept or sent.
- **FORMS-8** The inbox shows which form each message came from, with its answers.
- **FORMS-9** With `FORMS_ENABLED=false`, `/forms/…` and Admin → Forms are `404`. Each site has its own forms and inbox: the same slug on another site is another form, a submission belongs to the site it was sent on, and another site's forms and messages answer `404`.

## Comments

These come from the `comments` module ([guide](features/comments.md)); without it (or with `COMMENTS_ENABLED=false`) posts have no comment section, and `/comments` and Admin → Comments are a `404`.

- **COMMENTS-1** Guests can comment on a live post with a name and email. A new comment waits for approval and isn't shown until then, and staff with `comments.moderate` are told about it, with the comment rendered from Markdown.
- **COMMENTS-2** Moderators see the queue with counts by status, and approve or delete comments; both are in the audit log. An approved comment shows at once to everyone reading the page. Visitors get its sanitized HTML, with links marked `nofollow ugc`, and never the commenter's email.
- **COMMENTS-3** Someone signed in whose comment was approved before is approved at once, unless the settings hold every comment. Anyone whose comment was marked spam stays spam, and moderators aren't told. A guest can type anyone's address, so a typed address never earns approval, and spam under it never follows the account it belongs to.
- **COMMENTS-4** Comments with the hidden field filled in or sent too fast are refused, as are bodies under 2 characters and guests without a name and email; nothing is kept. Each visitor may send five a minute; more get `429`.
- **COMMENTS-5** Comments are open on posts and closed on pages by default (both set in the module's settings), and never open on drafts; each page can switch them on or off for itself. With **Who may comment** set to signed-in people, guests are refused, and a signed-in comment carries the account's name.
- **COMMENTS-6** Replies go one level deep: a reply to a reply goes under the top comment. A comment waiting for approval can't be answered. Comments show oldest first, each followed by its replies.
- **COMMENTS-7** Only staff with `comments.moderate` reach the queue and approve, mark as spam or delete comments; editors and customers get `403`, guests are sent to sign in. The queue filters by status.
- **COMMENTS-8** With `COMMENTS_ENABLED=false`, posts have no comment section, and `/comments` and Admin → Comments are `404`.

## Reports

These come from the `reports` module ([guide](features/reports.md)); without it (or with `REPORTS_ENABLED=false`) there are no report links, and `/reports` and Admin → Reports are a `404` (test `reports_9`).

- **REPORT-1** Only signed-in members with a confirmed address may report (guests get `401`, unconfirmed accounts `403`), and only what they can see: a report of something gone, hidden from them (a comment waiting for approval, a comment on a draft), or of a kind no running module offers is refused with `404` (test `reports_2`).
- **REPORT-2** One report per person per thing: reporting again changes nothing and looks the same (test `reports_1`).
- **REPORT-3** Each member may send 10 reports an hour; more get `429`. The reason is one of the five offered and the note plain text of at most 1,000 characters (tests `reports_2`, `reports_3`).
- **REPORT-4** Members can't report what they wrote themselves (test `reports_2`).
- **REPORT-5** Staff need `reports.manage` and see their site's reports only, each thing once with its count, reasons and notes, never who reported it. Resolving runs one of the actions the thing's module offers, or none, closes every open report of it, is audited (`report.resolved`), and sends each reporter the outcome, never who resolved it. Assistants do the same with `reports_list` and `reports_resolve` (tests `reports_4`, `reports_5`, `reports_6`, `reports_8`, `reports_11`).
- **REPORT-6** "Suspend the author" needs `users.manage` too and the password confirmed in the last three hours, never suspends staff on any site (or the person resolving, or anyone with as many permissions as they have), and hides the thing when its module offers "hide". Assistants can't suspend (tests `reports_7`, `reports_11`).
- **REPORT-7** A member's reports are in their data export, and deleting their account deletes them (test `reports_10`).
- **REPORT-8** Comments can be reported while approved on a live page. Hiding one marks it as spam; deleting it deletes its replies too, as in the comments queue (tests `reports_2`, `reports_5`, `reports_6`).

## Profiles

The [profiles](features/profiles.md) module: members' public pages.

- **PROFILE-1** A profile is seen only while its member has it on, staff haven't hidden it and the member isn't suspended; otherwise `/people/{handle}` answers `404`. Settings → Public profile needs a signed-in member with a confirmed address (test `profiles_1`).
- **PROFILE-2** A handle is 3 to 30 of `a-z`, `0-9`, `-`, `_`, starts with a letter, is unique on the site, and isn't reserved (`admin`, `support`, `settings`…, or starting with `admin`, `staff`, `support`, `team`…) or a staff member's name. A display name equal to a staff member's name is refused unless it's theirs (tests `profiles_2`, `profiles_3`).
- **PROFILE-3** The bio is plain text of at most 600 characters, the display name at most 60, and neither (nor a link's label) may hold control characters or the marks that reorder text (line breaks are kept in the bio); at most five links, each an `http(s)` address with a host, shown with `rel="nofollow ugc noopener noreferrer"` (test `profiles_4`).
- **PROFILE-4** A picture is an image of at most 5 MB and 12,000 pixels a side, stored as a 256-pixel square WebP made from its pixels, so nothing else in the file is kept; a new or removed picture deletes the old file. Six uploads a minute (test `profiles_5`).
- **PROFILE-5** Profiles carry `noindex` and stay out of the sitemap unless their member lets search engines find them, which only applies while the profile is shown; suspending the member, from Users or the reports queue, takes it out of the sitemap at once (test `profiles_6`).
- **PROFILE-6** Staff with `profiles.manage` hide and show profiles; each is audited and the member is told. The member's own saves don't undo it (test `profiles_7`).
- **PROFILE-7** Members may report a profile they can see; **Hide the profile** in the reports queue hides it (test `profiles_8`).
- **PROFILE-8** A member's profiles are in their data export; deleting the account deletes them and their pictures (test `profiles_9`).

## Submissions

The [submissions](features/submissions.md) module: members' entries of the content types staff open.

- **SUBMIT-1** Members post entries only of types staff opened, signed in with a confirmed address; `/submissions` and its forms answer `404` for other types and for anyone else's entries. Closing a type stops new entries and changes to old ones (test `submissions_1`).
- **SUBMIT-2** A type opens only when the member form can fill in every field it has; pages never open. Settings per type: review on or off, entries a member may start a day and ones not live yet they may have, each 1 to 100. Only staff who may publish a type can open it without review. Changes are audited (test `submissions_2`).
- **SUBMIT-3** A title of at most 255 characters and a summary of at most 500, each one line without control or invisible characters, and a Markdown text of at most 20,000, and the type's fields checked as the editor checks them. The text and Markdown fields may hold no HTML, none of the site's blocks and no heading attributes (`{#id .class}`), and show only pictures the member uploaded; picture fields take only those (test `submissions_3`).
- **SUBMIT-4** Limits per type and member on entries started in 24 hours and on drafts, waiting and sent-back ones together. Pictures are images of at most 5 MB, made again from their pixels; at most 20 a day, 200 and 250 MB in all per member, deleted only while no entry of theirs shows them. Ten saves, uploads and deletions a minute (tests `submissions_4`, `submissions_5`, `submissions_14`).
- **SUBMIT-5** Sending an entry of a reviewed type makes it wait, and staff with `submissions.manage` are told; otherwise it goes live. Saving a live entry of a reviewed type takes it off the site until it's approved again, and an entry staff sent back waits for review when sent again, whatever its type. An entry keeps its address once sent. Withdrawing deletes it (test `submissions_6`).
- **SUBMIT-6** Staff with `submissions.manage` see the queue; approving also needs permission to publish the type, names the version of the entry staff looked at (one its member changed since is refused) and goes through the editor's own save. Sending back needs a reason, which the member sees. Each decision is audited and the member is told, with a link to the entry's own site (tests `submissions_7`, `submissions_13`).
- **SUBMIT-7** Members may report a live entry; **Take the entry down** (or suspending its author from the queue) sends it back, and it waits for review before it's live again. Suspending a member, from anywhere, sends back their live entries on every site (tests `submissions_8`, `submissions_15`).
- **SUBMIT-8** A member's entries and pictures are in their data export; deleting the account deletes them and the pictures' files (test `submissions_9`).

## Notifications

These come from the `notifications` module ([guide](notifications.md)); without it (or with `NOTIFICATIONS_ENABLED=false`) nothing is kept for the bell and Admin → Notifications is a `404`.

- **NOTIFICATIONS-1** A notice reaches the staff who may act on it (publishers, for a change waiting for review), never the person who caused it: in the admin's bell, which updates at once, and by email with a link.
- **NOTIFICATIONS-2** The bell and Admin → Notifications show notices in the reader's language, with the unread count. Customers get `403`.
- **NOTIFICATIONS-3** Opening a notice marks it read and goes where it points, but only within the site: a stored address elsewhere leads back to the list. Someone else's notice is a `404`, and **Mark all as read** marks only your own.
- **NOTIFICATIONS-4** Each person chooses, per kind of notice, whether it reaches them in the app and by email. Security notices (a password change) are emailed whatever was chosen. Only kinds the app declares, and channels that can be switched, are stored.
- **NOTIFICATIONS-5** Account notices reach customers by email only, never in the app.
- **NOTIFICATIONS-6** A proposed change tells the publishers, linking to the page's editor, and a scheduled page going live tells its author.
- **NOTIFICATIONS-7** A module that sends its own email for a notice (a new comment) sends that one email, not a second. Switching that kind's email off stops it, while the bell still shows the notice.
- **NOTIFICATIONS-8** Only its owner may listen on a person's notification channel.
- **NOTIFICATIONS-9** A person's notices are in their data export and are deleted with their account.
- **NOTIFICATIONS-10** `notifications:prune` deletes read notices older than `NOTIFICATIONS_KEEP_DAYS` (90) and unread ones older than a year.
- **NOTIFICATIONS-11** With `NOTIFICATIONS_ENABLED=false`, no notices are kept and Admin → Notifications is a `404`.
- **NOTIFICATIONS-12** Someone who proposed a change hears whether it was approved and published or turned down. Withdrawing their own change tells nobody.
- **NOTIFICATIONS-13** A post's author hears about a comment once it shows, not while it waits for approval.
- **NOTIFICATIONS-14** Someone who chooses the daily digest gets their notice emails together in one email from `notifications:digest`, and none when there's nothing new. Security notices still go at once, and the bell still shows everything.
- **NOTIFICATIONS-15** Staff can have chosen kinds of notice posted to their chat through a webhook address: `https://` on a public host, stored encrypted and shown only by its host. Nothing is posted until a kind is ticked for chat, and removing the address stops it.
- **NOTIFICATIONS-16** What people typed is escaped in Discord and Teams notices, so a name or comment can't become a link or formatting there.

## Email delivery

The provider that carries the site's email is chosen at Admin → Settings → Email ([guide](features/email-delivery.md)), in place of `.env`. Its tests are `mail_<n>_…` in `modules/admin/tests/mail_settings.rs` (the screen is the admin module's).

- **MAIL-1** Only roles with `settings.manage` open the email delivery page; others get `403`. Without a saved provider it shows the mailer `.env` sets.
- **MAIL-2** Saving a provider needs a confirmed password and is in the audit log. Its key is stored encrypted and never sent back to the browser, and the sender address is stored lower-case.
- **MAIL-3** Each provider needs its own key: saving the same provider again keeps its key, but switching to another needs that one's. Mailgun also needs its domain.
- **MAIL-4** An SMTP server must be a public host (not `localhost` or a private address) on port 587, 465 (with TLS), 2525 or 25; local development allows any port.
- **MAIL-5** Once a provider is saved, every email goes through it, from its sender name and address.
- **MAIL-6** Without a saved provider, email goes out as `.env` says.
- **MAIL-7** An admin can send a test email to themselves.
- **MAIL-8** Removing the provider hands email back to `.env`.
- **MAIL-9** When the main provider can't send (an error or a rate limit), the next backup takes the email at once, and the main one rests for 5 minutes, so the next emails go straight to the backup.
- **MAIL-10** A recipient the provider refuses (an inactive or invalid address) isn't tried on the backups.
- **MAIL-11** Once there's a main provider, up to three backups can be added, each with its own key (kept when saved again without one, never shown), and each can be sent a test. Removing the main provider makes the first backup the main one. Adding, changing and removing backups needs a confirmed password and is in the audit log.
- **MAIL-12** The page checks the sender domain's SPF, DKIM and DMARC records over DNS over HTTPS and shows which are found or missing. Only roles with `settings.manage` can run the check.

## Email

These come from the `email` module ([guide](features/email.md)); without it (or with `EMAIL_ENABLED=false`) Admin → Email is a `404` and account emails go out as built in.

- **EMAIL-1** Only staff with `email.templates` see and edit templates (`/admin/email`); other staff and customers get `403`, guests are sent to sign in.
- **EMAIL-2** The first time a site's templates are opened, it gets a `message` template and a marketing `newsletter` template, once, in the starter look chosen in its settings.
- **EMAIL-3** Templates are MJML. A save whose MJML doesn't compile, or whose key isn't 2 to 64 lowercase letters, digits, dashes and dots starting with a letter, is refused and nothing is kept.
- **EMAIL-4** Each save keeps a new version of the template in its language, with an optional note, and is in the audit log. Restoring an old version saves a copy of it as the newest, so nothing is overwritten. The editor lists the history and the variables the template uses.
- **EMAIL-5** The live preview renders a template in the site's email style with sample values, escaped, and shows the subject, the variables and any MJML problems.
- **EMAIL-6** A test send goes only to the staff member who asked, without an unsubscribe link, and is in the send log as a test. Marketing email, tests included, goes out only once the site has a postal address.
- **EMAIL-7** Marketing email carries an unsubscribe link and a `List-Unsubscribe` header. The send log keeps a hash of the address, never the address.
- **EMAIL-8** With `EMAIL_ENABLED=false`, Admin → Email is a `404`.
- **EMAIL-9** Marketing email stops at any suppression of its address: for its source (an unsubscribe from the newsletter stops only the newsletter), for all marketing, or for all email. Transactional email stops only at a suppression for all email (a bounce or a complaint), never at an unsubscribe. A stopped email is logged as suppressed, with the reason, and not sent.
- **EMAIL-10** Opening an unsubscribe link only asks; choosing unsubscribes the address from that source, or from all marketing when the link offers it. A mail app's one-click `POST` unsubscribes at once. A link made for another address is a `404`.
- **EMAIL-11** A provider's bounce report to `/email/webhooks/<provider>` counts only when signed with the secret saved for that provider: before one is saved the address is a `404`, and a wrong signature gets `401`. A hard bounce marks the email bounced and suppresses the address for all email.
- **EMAIL-12** Soft bounces suppress an address only once it has had as many in 30 days as the site allows (3 by default).
- **EMAIL-13** Staff with `email.manage` find an address on the suppression list by typing it, add one and take one off. The list keeps only hashes, and the audit log never names the address.
- **EMAIL-14** Staff with `email.manage` see the send log, filtered by status, with the week's counts. Under bounce settings they save a webhook secret for each saved API provider (SMTP takes none), stored encrypted and never sent back to the browser; leaving one empty keeps it, and removing one deletes it. Changes are in the audit log.
- **EMAIL-15** A person's sends and suppressions are in their data export. Deleting their account deletes their sends but keeps the suppression, which is only a hash. `email:prune` deletes log entries older than the site's setting (90 days by default).
- **EMAIL-16** A provider that refuses the address itself (Postmark's inactive recipient, an SMTP `550`) is a hard bounce at once: the email is marked bounced, the address is suppressed, the job isn't retried, and nothing more is sent to it.
- **EMAIL-17** Account emails (a password reset and the like) come in the site's email style and footer, with their own wording and link.
- **EMAIL-18** With account emails set to editable, staff with `email.templates` can rewrite the four account templates (`core.*`), but a version without its link (`{{ url }}`) is refused, and no new `core.` key can be made. If a saved version can't be rendered, the built-in email goes out instead, so the person can still get in.
- **EMAIL-19** Without the email module, account emails still go out, built in.
- **EMAIL-20** A site may keep the built-in account emails instead of its own style.
- **EMAIL-21** Each provider, backups included, reports bounces through its own webhook, checked with its own secret; another provider's secret doesn't work there.
- **EMAIL-22** Staff with `email.manage` can have the MJML API compile templates instead; saving the choice checks the id and secret with the API, is in the audit log, and never shows the secret again. Then the API's errors refuse a save, and its HTML is what's sent, fetched once per source and then cached. When the API can't be reached, the built-in compiler takes over.
- **EMAIL-23** A saved SMTP or bounce mailbox password stays with its server: changing the host, port or username needs it typed again. The bounce settings ask for the password, the mailbox is read on port 993 at the host's public addresses only, and a blank webhook secret (or a Resend secret without a key) never accepts a report.

## Newsletter

These come from the `newsletter` module ([guide](features/newsletter.md)), which sends through the email module; without it (or with `NEWSLETTER_ENABLED=false`) `/newsletter` and Admin → Newsletter are a `404`.

- **NEWSLETTER-1** Signing up at `/newsletter` keeps the address, lower-cased, as pending, with its source and language, and emails a confirmation link. Opening the link only asks; confirming subscribes. Signing up again gets the same answer whether or not the address is known, and a confirmed subscriber gets no new email. An unknown link says to sign up again.
- **NEWSLETTER-2** Sign-up refuses a filled hidden field, a form sent too fast and an invalid address; nothing is kept or sent.
- **NEWSLETTER-3** The unsubscribe link only asks when opened. A click, or a mail app's one-click `POST`, unsubscribes, suppresses the address for the newsletter in the email module (as a hash), and counts once for the campaign it came from if that campaign reached the subscriber. Signing up and confirming again is new consent and lifts the suppression.
- **NEWSLETTER-4** Staff with `newsletter.manage` write campaigns in Markdown, for every subscriber or one language, in a marketing template; a transactional one is refused. The preview shows the rendered, sanitized email in each language and how many confirmed subscribers it will reach. A test goes only to the staff member, marked `[Test]` and untracked. A campaign never tracks more than the site's tracking setting allows, and creating one is in the audit log.
- **NEWSLETTER-5** Sending a campaign counts its recipients, queues its first batch and is in the audit log. A sent campaign can't be sent again or edited.
- **NEWSLETTER-6** Each batch emails the confirmed subscribers in the campaign's language, each with their own unsubscribe link and the postal address, logs each email, and marks the campaign sent when the list runs out.
- **NEWSLETTER-7** Importing and exporting subscribers as CSV also needs `newsletter.export`, and both are in the audit log. Exported cells a spreadsheet would read as a formula get a leading `'`. An import takes each row's language, status and tags, skips invalid addresses and ones already on the list, falls back to the default language and to pending, and marks the new subscribers as imported.
- **NEWSLETTER-8** Only staff with `newsletter.manage` (admins, and any role given it) see subscribers and campaigns; others get `403`, guests are sent to sign in. The list never shows unsubscribe tokens. Staff can delete a subscriber.
- **NEWSLETTER-9** A ```` ```newsletter ```` block in a page links to the sign-up form, its text escaped.
- **NEWSLETTER-10** With `NEWSLETTER_ENABLED=false`, `/newsletter` and Admin → Newsletter are `404`.
- **NEWSLETTER-11** Each site has its own list: the same address signs up separately on each, with links to that site, a campaign goes only to its site's subscribers, and another site's subscribers answer `404`.
- **NEWSLETTER-12** A campaign can be scheduled for a tagged audience. It starts at its time (`newsletter:send-scheduled`) and goes out in batches of `NEWSLETTER_PER_MINUTE` (60) a minute, skipping suppressed addresses. Pausing stops the next batch, resuming carries on after the last subscriber reached, and nobody is emailed twice. With tracking set to counts only, opens and clicks are counted through signed addresses and nothing is kept about who. The campaign's page shows how many were queued, suppressed, opened and clicked.
- **NEWSLETTER-13** With tracking per person, where the site allows it, each open and click is kept against that email's send. UTM tags can be added to links to the site. A campaign pauses itself when more of its emails bounce than the site allows (5 in 100 by default), until staff resume it anyway. Cancelling stops it for good and is in the audit log.
- **NEWSLETTER-14** Subscribers have tags, from staff, CSV imports and sign-up blocks. A block's tag applies only if the site already has it, so visitors can't make tags. A tag nobody has any more is deleted, and a deleted subscriber's tags go with them.
- **NEWSLETTER-15** An address suppressed for all email (a hard bounce or a complaint) gets no confirmation email, and the visitor sees the usual answer. An address that only unsubscribed can sign up again.
- **NEWSLETTER-16** Audiences (tags, sources, language) are saved by name to reuse in any campaign. Saving under the same name replaces one, only the site's own tags are kept, an unknown language is refused, and saving is in the audit log.
- **NEWSLETTER-17** With **Offer the newsletter to members** on (it's off by default), sign-up and the profile page offer the newsletter, unticked. Ticking it at sign-up subscribes once the account's address is confirmed, with no confirmation email of the newsletter's own, and the profile switches it off (suppressing the address) and on again. Where the site doesn't confirm members' addresses, the newsletter sends its own confirmation link. With the option off nothing is offered and a ticked choice changes nothing.
- **NEWSLETTER-18** A campaign can be written in MJML as the whole email: it must compile and keep its unsubscribe link (`{{ unsubscribe_url }}`), and switching the editor to MJML starts from the template with the Markdown in it. A campaign can be kept as a marketing template of the email module, under a key made from its name (`spring-sale`, `spring-sale-2`); Markdown campaigns can't use such a template, since it has no `{{ content }}`.
- **NEWSLETTER-19** In a CSV export, a cell a spreadsheet would run as a formula (starting with `=`, `+`, `-`, `@`, a tab or a carriage return) gets a leading `'`.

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
- **MOD-4** A module from the registry is pinned to the commit it was listed at: `module:add` refuses a clone that isn't that commit. `module:update` refuses a repository whose module has another name.
- **MOD-5** A module's permission keys start with its name, or with a prefix it took over from the core (`Module::permission_prefixes`) that no installed module is named. Any other key is left out with a warning, so one module can't declare another's permissions.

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
- **TYPE-13** A global's values are checked like an item's fields, and every site page gets them as `modules.pages.globals.{key}.{field}`, shown as an item's fields are (Markdown as safe HTML, a choice by its label, a group as a list of entries).
- **TYPE-14** Each other language has its own copy of a global's text, long-text and Markdown fields, all optional; the rest is shared, an empty field shows the original's, and visitors get the language the site speaks to them in.
- **TYPE-15** Defining globals takes `content_model.manage` and filling them in `globals.edit`, for people and AI assistants alike. A global's key never changes, each site has its own, and adding, changing, filling in and removing one is recorded in the audit log.
- **TYPE-12** Defining types takes `content_model.manage`. Each defined type has its own view, create, edit, publish and delete permissions, which the roles editor lists; AI assistants define and remove types with the same permission and checks.
- **TYPE-13** A link or colour field's stored value is checked again when it's shown: one that isn't an allowed address or colour isn't shown.

## Search

- **SEARCH-1** `/search` finds only live pages, never drafts or the trash, matching titles, excerpts and bodies regardless of case. Queries under two characters return nothing, and `%` and `_` match themselves.
- **SEARCH-2** Visitors search in their language: matching translations first, then pages matching in their original language, linked in the visitor's language when a translation exists.
- **SEARCH-3** Result snippets are plain text (no HTML from page bodies), and result pages are hidden from search engines. Text whose letters change length when lowercased (`İ`, `K`) never breaks a snippet.
- **SEARCH-4** `search:setup` makes a dedicated engine ready: it does nothing for `database` or `discard`, stops with a clear message when Meilisearch doesn't answer (before touching any index), then creates the indexes with their settings before importing the pages.
- **SEARCH-5** A Meilisearch setup that would expose the index is reported on Admin → System and by `doctor`: no key or one under 16 characters in production, or a key sent over plain `http://` to a public address (service names, `.internal`, `.local` and private addresses count as private).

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
- **MENU-8** The menu tables' migrations are the menus module's. The two that took over the menu parts of kernel migrations (submenus, menus per site) do nothing where those already ran.

## Search engines and old links

- **SEO-1** Every public page's `<title>` (`Page · Site name`, or the site name on the home page) and description (the excerpt, else the site's tagline) are in the server's HTML, so crawlers and link previews see them without JavaScript. So are the canonical URL and Open Graph/Twitter tags, and the document's language is the page's. Drafts previewed by staff, account and sign-in pages are marked `noindex`. `robots.txt` keeps crawlers off account and API addresses and points to `/sitemap.xml` while the sitemap module runs (test `seo_module_1`).
- **SEO-2** When a page's or translation's slug changes, by whatever route (saving, approving a change, restoring a revision), the old address answers with a permanent (`301`) redirect to the current one. Every earlier address points straight at the newest, a slug in use again serves its page, and redirects lead only to live pages: drafts and trashed pages stay `404`. A draft given a live page's old slug doesn't break that page's redirect: visitors still follow it, while staff previewing see the draft.

- **SEO-4** A page's search title, meta description and share image replace its title, excerpt and generated `/og/` card (the og_images module) in the head when set; empty ones fall back. Translations fall back to their own title and excerpt.
- **SEO-5** A page hidden from search engines is marked `noindex` and left out of the sitemap, and stays open to visitors.
- **SEO-6** The search title is at most 120 characters, the description at most 300, and the share image must be an image in the media library; the same rules hold for posts.
- **SITEMAP-1** `/sitemap.xml` lists every page the running modules serve to visitors: the home page, live pages and posts that aren't hidden from search engines (each language version with `hreflang` alternates), each content type's list with live items, tags with live pages, and modules' own pages (contact, events, bookings services that take bookings). Never drafts, scheduled or trashed pages, and each address once (tests `sitemap_1`, `sitemap_2`).
- **SITEMAP-2** Page edits, translations, unpublishing and scheduled publishing show in the sitemap on the next request (test `sitemap_3`).
- **SITEMAP-3** Staff with `sitemap.manage` see every public page under its module's groups and can leave pages out (the choice follows a page to a new address), leave whole groups out (their new pages too) and add addresses on the site; new pages are listed until left out. Each change is audited and shows at once. Assistants do the same with `sitemap_pages` and `sitemap_choose` (tests `sitemap_4`, `sitemap_6`, `sitemap_9`).
- **SITEMAP-4** An added address is a path on the site from `/`: one with a host, `//`, spaces or backslashes is refused, and at most 1,000 are kept (test `sitemap_5`).
- **SITEMAP-5** Each site has its own choices (test `sitemap_7`). Switched off, `/sitemap.xml` and the screen answer `404` and robots.txt doesn't name a sitemap (test `sitemap_8`).
- **PREVIEW-1** Staff who may edit a page can make preview links to it lasting 1, 7 or 30 days, and revoke them; both are audited.
- **PREVIEW-2** A valid link shows the page as currently saved, to anyone, with a preview banner, `noindex` and `no-store`; it's never in the sitemap.
- **PREVIEW-3** Wrong, changed, expired and revoked tokens, and links to trashed pages, get a 404. A link shows only its own page, never other drafts.
- **CALENDAR-1** The calendar lists published items of the types the user may view, by publish day, filterable by type, with the most recently published ones.
- **CALENDAR-2** Only someone who may publish an item's type can move it, only while it's scheduled, and only to a future time; the move keeps a revision and is audited.

## Accessibility

These come from the `accessibility` module ([guide](features/accessibility.md)).

- **A11Y-1** `accessibility:check` (daily, or *Check now* under Admin → Accessibility) checks every live page as the site renders its body; drafts aren't checked. An image without alt text and a link without words each show as a problem to fix, and fixing them clears the page (test `accessibility_1`).
- **A11Y-2** Saving a page or translation checks that page again at once; translations are checked in their own language; a heading that skips a level or a second h1 is a warning; a page that leaves the site keeps no problems (tests `accessibility_1`, `accessibility_2`).
- **A11Y-3** Staff who can view pages see each page's problems with how to fix them, the theme's contrast in light and dark against WCAG AA, and whether the page template sets a language, and can start a check; the overview shows how many pages have problems to fix. Others get `403` (tests `accessibility_1`, `accessibility_3`).
- **A11Y-4** With `ACCESSIBILITY_ENABLED=false` nothing is checked, Admin → Accessibility is a `404` and `accessibility:check` isn't scheduled (test `accessibility_4`).
- **A11Y-5** Each site's pages are checked and listed on their own (test `accessibility_5`).

## Feedback

These come from the `feedback` module ([guide](features/feedback.md)).

- **FEEDBACK-1** A visitor votes once a day in each poll: a second vote from the same address and browser that day is refused, and the next day they may vote again. A signed-in person votes once for good. Each vote is broadcast on the public channel `feedback.{page}` without its counts (tests `feedback_1`, `feedback_3`).
- **FEEDBACK-2** A vote must fit its poll: one choice, or several where the poll allows them, each one of its answers; a poll that isn't on a live page is a `404`. Voters see the results once they've voted, unless the poll keeps them for staff; staff who can view pages always see them (test `feedback_2`).
- **FEEDBACK-3** Posts ask "Was this page helpful?" by default and pages don't; a page's own switch wins over its type's setting. A visitor answers once a day, or once with an account; the honeypot turns bots away, and Turnstile checks answers with a comment when it's set up (test `feedback_4`).
- **FEEDBACK-4** Admin → Feedback lists pages with answers, the least helpful first with their comments, and every live poll's results, for staff who can view pages. Others get `403` (test `feedback_5`).
- **FEEDBACK-5** A signed-in person's answers and votes are in their data export and go with their account (test `feedback_6`).
- **FEEDBACK-6** With `FEEDBACK_ENABLED=false` nothing is asked or taken and Admin → Feedback is a `404` (test `feedback_7`).

## Broken links

These come from the `link_checker` module.

- **LINKS-1** `links:check` (daily, or *Check now* under Admin → Broken links) checks every link in live pages and their translations; drafts aren't checked. Anchors, `mailto:`/`tel:` links and files are left alone. Links within the site are checked against what it serves: live pages and translations, posts, tags and the fixed routes; an old address that redirects to a live page counts as moved, not broken. Links to other sites are asked with `HEAD`, then `GET` when `HEAD` is refused, under a user agent naming the site, with a timeout, a few hosts at a time and a pause between requests to one host. Redirects are followed one hop at a time (5 at most), and no hop to a private, loopback or link-local address, or a name without a public address, is ever requested. The pages that use each link are kept.
- **LINKS-2** Links no live page uses any more are forgotten.
- **LINKS-3** Staff who can view pages see the broken and moved links with the pages that contain them, and can start a check; the overview shows how many are broken. Others get `403`.
- **LINKS-6** `links:check` is scheduled (`SCHEDULE_LINKS`, daily by default).
- **LINKS-7** With `LINK_CHECKER_ENABLED=false`, Admin → Broken links is a 404, the overview has no broken-links card and `links:check` isn't scheduled.

## Feature flags and experiments

These come from the `feature_flags` module; without it (or with `FEATURE_FLAGS_ENABLED=false`) every flag is off.

- **FLAGS-1** Only staff with `feature_flags.manage` add, change and remove flags; keys are unique per site, and each change is audited (test `flags_1`).
- **FLAGS-2** A flag is off, on for everyone, or on for some: the roles listed, and a share of visitors that stays with the same visitors as it grows. Guests count toward a share only after agreeing to analytics, and bots never (test `flags_2`).
- **FLAGS-3** `flag` and `experiment` blocks keep their key through the page sanitizer, so the site's script can follow them (test `flags_3`).
- **FLAGS-4** An experiment counts signed-in people and visitors who agreed to analytics, never staff or bots; it keeps only per-version counts, and works out each visitor's version itself (test `flags_4`).
- **FLAGS-5** Keeping a version writes it into each page with the block, keeps the page before as a revision, ends the experiment and shows that version to everyone (test `flags_5`).
- **FLAGS-6** With the module off, its admin is gone, the site gets no flags, and `active` says off (test `flags_6`).

## Exports

- **EXPORT-1** A list downloads with the list's own filters, as CSV or Excel, with column names in the person's language and a form's questions as columns (test `exports_1`).
- **EXPORT-2** A download needs the list's own permission (403 otherwise), an unknown list is a 404, and the Export button is offered only for lists the person may export (test `exports_2`).
- **EXPORT-3** Every download is in the audit log as `export.downloaded`, with the list, rows and format (test `exports_1`).
- **EXPORT-4** CSV cells that start like a formula stay text (test `exports_1` and the writer's unit tests).
- **EXPORT-5** With the module off, the downloads are gone and no list is offered (test `exports_4`).

## Events

These come from the `events` module; without it (or with `EVENTS_ENABLED=false`) events, `/events` and its feeds are 404.

- **EVENTS-1** An event's dates follow its repeat (weekly or monthly, until a date, at most 500 dates or two years ahead) in its own time zone, minus its skipped dates; a monthly event on the 31st skips shorter months. The grid and the feed show the same dates (tests `events_1` and the schedule's unit tests).
- **EVENTS-2** The feed has one entry per event with its repeat rule (`RRULE` ending at its last date) and skipped dates (`EXDATE`), in its time zone; all-day events are dates (test `events_1`).
- **EVENTS-3** `/events` lists what's coming soonest first, with a repeating event at its next date, and past events below; drafts don't show; a tag narrows it, and an unknown tag is a 404 (test `events_4`).
- **EVENTS-4** People sign up only for an event that takes sign-ups and a date that hasn't started, past the honeypot. Past the event's places they go on the waiting list; each date has its own places (tests `events_2`, `events_5`).
- **EVENTS-5** Signing up again with the same email for the same date changes nothing and resends that sign-up's email, so the form never says who has signed up (test `events_2`).
- **EVENTS-6** When someone with a place cancels (their own link, or staff), the longest waiting gets the place and an email (tests `events_3`, `events_7`).
- **EVENTS-7** `events:send-reminders` (hourly) emails people with a place once, in the day before their date, never those waiting (test `events_6`).
- **EVENTS-8** Only staff with `events.manage` see and cancel sign-ups; each cancel is audited, and the list exports with its filters (test `events_7`).
- **EVENTS-9** A start must be a real date and time and the time zone one offered; times are kept to the minute (test `events_8`).

## Maps

These come from the `maps` module; without it (or with `MAPS_ENABLED=false`) the map block isn't drawn, `/maps/places.json` and address search are 404 and no tile host is allowed. Location fields are the pages module's and keep working.

- **MAPS-1** A place needs both coordinates in range; they're rounded to six decimals, and the name (200) and address (300) are trimmed. A type's places reach its pages, `/maps/places.json?type=` (live items only, linked) and the `map` block, which lists its places as escaped text (test `maps_1` and the field's unit test).
- **MAPS-2** Address search is for staff, on the server only: Nominatim at most once a second for the whole site, with a User-Agent naming the site and not a person, and the same search answered from the cache for 30 days (test `maps_2`).
- **MAPS-3** Staff can choose Photon or Google, or switch search off, when no request is made (test `maps_3`).
- **MAPS-4** The content security policy allows a tile host only when it's chosen: OpenFreeMap by default, none for a map file on the site, and only `https://` hosts for another style (test `maps_4` and the tiles' unit tests).
- **MAPS-5** Switched off, maps serve nothing and allow no host (test `maps_5`).
- **MAPS-6** An address field that's been put on the map joins its type's places, with its lines as the marker's text; an address without coordinates doesn't (test `maps_6`).

## Browser notifications

These come from the `web_push` module ([guide](features/web-push.md)); without it, or until `WEB_PUSH_PUBLIC_KEY` and `WEB_PUSH_PRIVATE_KEY` are set, nothing is offered and the subscribe routes are `404`.

- **PUSH-1** A staff member's notice goes to each browser they switched on, encrypted for that browser and signed with the site's key, with a link into the admin (test `web_push_1`).
- **PUSH-2** The Browser choice follows In the admin until it's chosen; a kind cleared under Browser isn't pushed, and a browser switched off gets nothing (test `web_push_2`).
- **PUSH-3** A post going live is pushed once to the visitors who asked for every post or for one of its tags, and to nobody else; publishing it again sends nothing, and pages aren't announced (test `web_push_3`).
- **PUSH-4** A browser whose push service answers 404 or 410 is removed after that push; one that's only busy is kept (test `web_push_4`).
- **PUSH-5** Only `https://` push services with keys that can be read are kept, one subscription per browser; staff can stop offering new posts (test `web_push_5`).
- **PUSH-6** Without keys nothing is offered and `doctor` says how to make them (test `web_push_6`).
- **PUSH-7** A staff member's browsers are in their data export without their push address, and are deleted with their account (test `web_push_7`).

## Field types

Phone, money, address and opening-hours fields belong to the pages module. The site's country and time zone are its settings (**Admin → Settings → Pages**); without them, phone numbers need a `+` and times are in UTC.

- **FIELDS-1** Values are kept in one form however they were typed: a phone number in E.164, money in the currency's smallest unit, an address trimmed with an upper-case country. The site shows a phone number and an address for its own country, and spells out another country (test `fields_1` and the unit tests of `phones`, `money` and `postal`).
- **FIELDS-2** Numbers that aren't valid, unknown currencies, amounts with too many decimals or given as floating point, addresses with unknown countries or broken lines, and overlapping or impossible times are refused, each with its message. A local number needs the site's country (test `fields_2`).
- **FIELDS-3** "Open now" and when it changes are worked out on the server in the site's time zone. Times past midnight belong to the day they start on, and a date that differs replaces its weekday (test `fields_3` and the `opening_hours` unit tests).
- **FIELDS-4** A live item with opening hours is a `LocalBusiness` in its structured data, with its hours (and coming exceptions), phone, address (the site's country when it has none) and coordinates. The values are shared by its translations (test `fields_4`).

## AI writing assistant

These come from the `ai` module; without it (or with `AI_ENABLED=false`, or with no provider set up) the editor shows no assistant.

- **AI-1** Nothing shows, and nothing can be asked, until the provider under Settings → AI has what it needs (test `ai_1`).
- **AI-2** Only staff with `ai.use` who may edit the page ask for suggestions (test `ai_2`).
- **AI-3** A suggestion is returned, never saved; only what the editor's form holds is sent. Taking one and saving the page is a normal save with a revision (tests `ai_3`, `ai_4`).
- **AI-4** Short texts go to the quicker model and rewrites to the writing model; Anthropic gets `anthropic-version: 2026-10-21` and no sampling settings (tests `ai_3`, `ai_4`).
- **AI-5** Once the month's `monthly_tokens` are used, nothing more is sent (test `ai_5`).
- **AI-6** Each person may ask `AI_PER_MINUTE` times a minute (test `ai_6`).
- **AI-7** An OpenAI-compatible service at the configured address works without a key (test `ai_7`).
- **AI-8** Refusals and provider failures are told plainly, as a message on the action (test `ai_8`).
- **AI-9** Each request is in the audit log with the page and the action, never the text (test `ai_3`).
- **AI-10** The API key is stored encrypted, never sent back to the browser, kept when the field is left blank, and removed with `false` (test `ai_9`). Changing the provider or the address while keeping a saved key is refused: the key is entered again or removed, so it only goes where it was entered for (test `ai_the_key_is_only_sent_where_it_was_entered_for`).

## AI assistants (MCP)

These come from the `mcp` module ([ai-assistants.md](ai-assistants.md)), with sign-in from the `oauth` module (see [Apps and sign-in](#apps-and-sign-in-oauth)); without it (or with `MCP_ENABLED=false`) `/api/mcp` and Settings → AI assistants answer 404, and so do the OAuth endpoints while no other module takes their tokens.

- **MCP-1** An assistant works as the person who connected it: it is offered only the tools that person's permissions allow, and nothing at all unless they're staff (`admin.access`). Each tool goes through the same checks, publishing rules and approvals as the admin, and what it changes is audited as that person's action, marked `"via": "AI assistant (<name>)"`.
- **MCP-2** A connection either reads or reads and changes. A read-only one is not offered, and can't call, tools that create, change or remove anything. The person chooses on the consent screen (reading only unless they tick "Make changes you could make") or when making a personal token.
- **MCP-3** Apps sign in with OAuth 2.1: the authorization-code grant with PKCE (S256 only), as public clients registered dynamically. A code works once, for 10 minutes, only for the app and redirect address it was issued to, and only with its verifier. Redirect addresses are `https`, `http` to the loopback address, or an app's own scheme, without a fragment, and must match a registered one exactly; otherwise the sign-in shows an error and doesn't redirect.
- **MCP-4** Access tokens last an hour; refresh tokens 30 days and work once: using one again ends the connection. Codes and refresh tokens are claimed atomically, so two requests at once can't both use one. Expired tokens and apps nobody connected are deleted by `oauth:prune`. Personal tokens expire after 1–365 days. Only SHA-256 hashes are stored, and a token is shown once.
- **MCP-5** Changing or resetting a password, or deleting the account, ends every connection. Tokens are refused while their owner is suspended or is staff who owes two-factor authentication, and once their connection is disconnected or expired.
- **MCP-6** People can only see and disconnect their own connections; making a personal token needs a recent password confirmation (sudo mode) and staff access.
- **MCP-7** A connection and its tokens work only on the site where it was made. Each connection may make 120 requests a minute to `/api/mcp`.
- **MCP-8** Approving an AI assistant asks for the password, as making a token by hand does, and making a token needs the second factor staff need for the admin.

## Apps and sign-in (OAuth)

These come from the `oauth` module ([Apps and sign-in](features/oauth.md)), which the modules whose servers take its tokens require. The MCP rules above apply to AI assistants; these to every app.

- **OAUTH-1** The discovery document (`/.well-known/oauth-authorization-server`) lists the scopes of every switched-on server that takes the tokens. While none is on, the module serves nothing.
- **OAUTH-2** A sign-in is for one server on this site: the one at its `resource`, else the one that knows the first scope it asks for, else the one with a default scope (MCP). A `resource` on another site, or at a path no server is at, goes back to the app with `invalid_target`. Such errors go back to an app only if staff registered it; an app that registered itself gets the refusal page, since anyone can register one with any address (test `oauth_2`). That server says who may connect the app and lists what the consent screen shows: what comes with the connection, and optional scopes, unticked until the person ticks them. What the person may grant is asked again when they approve.
- **OAUTH-3** A code is good only for tokens for the server its sign-in was for (`invalid_target` otherwise). A token works only on a server whose scopes its connection holds: a token let into one server gets `401` from another.
- **OAUTH-4** An app staff registered for a site signs in only on that site, and `oauth:prune` never deletes it. Approving nothing (only optional scopes, none ticked) sends the app `access_denied`. An app staff registered asks only for what they let it: it connects to MCP only with `mcp:read` allowed, and makes changes there only with `mcp:write` (test `mcp_apps_staff_registered_get_only_what_staff_allowed`).

## Redirects and the 404 log

These come from the `redirects` module; without it (or with `REDIRECTS_ENABLED=false`) a 404 stays a 404 and isn't counted.

- **REDIR-1** Staff with `redirects.manage` add, edit and delete redirects from a path on the site to another path or to any `http(s)` address (only they can point the site at another one), permanent (`301`) or temporary (`302`), with an optional note. Each use is counted, with the time of the last. Adding, changing and removing them is in the audit log.
- **REDIR-2** A redirect applies only where nothing else answers: a live page at the same address wins. Paths are matched without their query string or trailing slash.
- **REDIR-3** A redirect can't start at the admin, sign-in, account or system paths, can't point at itself, and can't form a chain or a loop: its target may not be redirected, and no redirect may point at its source.
- **REDIR-4** Public `GET`s answering 404 are counted by path (no query string), with the first and last time seen; no address, browser or referrer is stored, bots and the admin aren't logged, at most 5,000 paths are kept, and paths not seen for 30 days are pruned by `redirects:prune`, scheduled with `cms:prune`. Each can be turned into a redirect, which clears it from the log, or dismissed.
- **REDIR-5** Renamed pages' old addresses (SEO-2) are listed beside the redirects, read-only.

## PDF

These come from the `pdf` module ([guide](features/pdf.md)); without it, or with `PDF_ENABLED=false`, pages have no PDF link and `/pdf/pages/{id}` is `404`.

- **PDF-1** A live page of a type chosen in the settings gets a link and a PDF with its title, fields, text and media library images. The PDF is kept on the media disk and served again until the page, its template, the accent colour or the font changes; then the next request builds a new one and deletes the old (test `pdf_1`).
- **PDF-2** Drafts and pages of types not chosen have no link and no PDF (test `pdf_2`).
- **PDF-3** What a writer types is printed as text, never run as Typst, and a template reads only the files the module gives it (the Markdown unit tests).
- **PDF-4** A template is saved only when it typesets, each save is a new version written to the audit log, and restoring copies an old version or the module's own as the newest (test `pdf_3`).
- **PDF-5** Other modules render their own templates with data, and a broken template is an error rather than an empty PDF (test `pdf_4`).

## QR codes

These come from the `qr_codes` module ([guide](features/qr-codes.md)); without it, or with `QR_CODES_ENABLED=false`, `/q/{code}` and `/qr.svg` are `404`.

- **QR-1** A code leads to its page's current address, in the code's language, tagged `utm_source=qr`, `utm_medium=print` and its campaign (`qr-{code}` when none is given), however often the page is renamed; a draft, a removed page or an unknown code is `404` (test `qr_codes_1`).
- **QR-2** Only people who may edit a page make, download and remove its codes; listing every code, and removing any, needs `qr_codes.manage`. Making and removing are audited (test `qr_codes_2`).
- **QR-3** The `qr` block's picture is drawn only for links signed with the app key, so the site makes codes for no one else's links; links are `http(s)` or paths on the site, and captions are escaped (test `qr_codes_3` and the block's unit tests).

## Bookings

These come from the `bookings` module ([guide](features/bookings.md)); without it, or with `BOOKINGS_ENABLED=false`, `/bookings` and its admin are `404`.

- **BOOK-1** A service's slots start at each opening of its hours, on its own clock, and every length plus gap after, while a booking fits before closing; closed dates have none. A slot is free when it's past the notice, within the days ahead, and clear of other bookings with the gap on both sides (test `bookings_1` and the opening-hours unit tests).
- **BOOK-2** A visitor books only a free slot, past the honeypot; anything else is refused with the times still free (test `bookings_1`).
- **BOOK-3** One time holds one booking: the check runs in a transaction and a unique index on service and held time settles two at once, so one books and the other is told it's just been taken (test `bookings_2`).
- **BOOK-4** Every email carries a calendar file with the booking's `UID`; moving raises its `SEQUENCE` so the entry is replaced, and cancelling sends `METHOD:CANCEL` and frees the time (test `bookings_3`).
- **BOOK-5** `bookings:send-reminders` (hourly) emails each confirmed booking once, in the day before it; waiting and cancelled bookings get none (test `bookings_4`).
- **BOOK-6** Only staff with `bookings.manage` see the week, confirm, cancel and book by hand; by hand takes any time clear of other bookings. Each is audited. The staff feed is served only with its signature; **Make a new address** ends every older address at once, for when someone who had it leaves, and is audited (test `bookings_5`).
- **BOOK-7** A service needs times, a time zone from the list and an address of its own; removing one removes its bookings (test `bookings_6`).
- **BOOK-8** Bookings made with an account or its email address are in its data export and deleted with it (test `bookings_7`).
- **BOOK-9** The bookings list and each service that takes bookings are public pages the sitemap lists; a paused service isn't (test `bookings_10`).

## Text messages

These come from the `sms` module ([guide](features/sms.md)); without it, `texts::send` answers `Unavailable`, nothing is texted and bookings asks for no number.

- **SMS-1** A booking with a mobile number gets its reminder by text as well, with the time in the service's zone and the link to move or cancel; a number on the booking form must have its country code (test `sms_1`).
- **SMS-2** A site sends at most its monthly limit of texts, counted per calendar month in UTC; later texts are held back, and admins who manage settings get one notice the first time (test `sms_2`).
- **SMS-3** A staff member's number counts once they type the code texted to it, within 15 minutes and five tries; only a hash of the code is kept (test `sms_3`).
- **SMS-4** Notices go by text only for kinds the person ticked under Text message, to a checked number (test `sms_3`).
- **SMS-5** Twilio and Vonage get the text with the site's keys, and a refusal is an error so the queue tries again (test `sms_4`).
- **SMS-6** A person's number is in their data export and deleted with their account; their texts stay counted without them (test `sms_5`).
- **SMS-7** With `SMS_ENABLED=false` nothing is texted and Admin → Text messages is a `404` (test `sms_6`).

## Addresses

These come from the `routes` module ([Addresses](features/addresses.md)); without it (or with `ROUTES_ENABLED=false`) the default language has no prefix, other languages use their code, slugs follow the built-in rules (PAGE-20) and mistyped addresses are a `404`.

- **ROUTES-1** `ROUTES_LANGUAGE_NAMES` gives languages other names in addresses, as `code:name` pairs (`ja:jp`); spaces around them don't matter.
- **ROUTES-2** A name that isn't `code:name`, names a language the site doesn't offer or one already named, isn't 2 to 20 lowercase letters, digits and dashes (starting and ending with a letter or digit), names two languages, is another language's code, or starts other addresses (a content type's prefix or one of the site's own, `RESERVED_PREFIXES`: `admin`, `api`, `login`…) is left out, so its language keeps its code. A language may keep its own code as its name. In turn, a content type staff define can't take a language's name as its address (ROUTES-12).
- **ROUTES-3** With a name, a translation lives at `/{name}/{prefix}/{path}`, its `hreflang` links and the sitemap use it, and the code's address redirects (`301`) to it for every content type. A first part that's neither a name nor a code is a `404`.
- **ROUTES-4** With `ROUTES_LANGUAGE_PREFIX=all`, the default language has a prefix too (`/en/pages/about`), its address without one redirects (`301`) there, and other languages are unchanged.
- **ROUTES-5** On an item whose address names a language, the interface is in that language for that request, whatever the visitor chose; it doesn't change their choice, and addresses without a language keep it.
- **ROUTES-6** `ROUTES_ADDRESS_LANGUAGE=false` keeps the visitor's language on those items.
- **ROUTES-7** With the module switched off, addresses work as without it: names and tidying don't apply.
- **ROUTES-8** Each site sets its slug rules in Admin → Settings → Routes: the longest slug (20 to 200 characters, 80 by default; a longer one ends at the last whole word that fits), words to leave out (unless that leaves nothing), and the fallback for a title with no Latin letters, the type and random letters or today's date. The editor's suggestion, the AI assistant's new items, imports and the demo content follow them; slugs staff type are kept as they are.
- **ROUTES-9** A public `GET` or `HEAD` for a content item's address (a type's prefix, with or without a language before it) that answers `404` is tried with doubled slashes collapsed, the trailing slash dropped and ASCII letters lowercased. When a live item (or an address one used to have) answers there, it redirects (`301`) to it with its query string; otherwise it stays a `404`. Percent-encoded addresses keep their case, other addresses and the admin aren't tidied, an address that answers is never touched, and each site can switch tidying off.
- **ROUTES-10** Mistakes in `ROUTES_LANGUAGE_PREFIX` and `ROUTES_LANGUAGE_NAMES` fail `doctor` and show in the admin's module checks, and the site runs with the default for each.
- **ROUTES-11** Tidying only ever leads to a path on the same site: a path with a backslash or anything but visible ASCII is left alone.
- **ROUTES-12** The default language can have a name too: with `ROUTES_LANGUAGE_PREFIX=all` and `en:english`, originals live at `/english/…`, and `/en/…` and the address without a prefix redirect (`301`) there. A content type defined in the admin can't take a language's name as its address.

## Plugins

These come from the `plugins` module ([guide](features/plugins.md)); without it (or with `PLUGINS_ENABLED=false`) Admin → Plugins is a `404` and no plugin applies. Rule PLUGIN-n is proven by the test `plugins_<n>_…` in `modules/plugins/tests/mod.rs`. Every process picks up a plugin switched on, off, changed or removed elsewhere within 5 seconds.

- **PLUGIN-1** An installed plugin is off on every site: its blocks stay code, its permissions don't exist and its origins aren't added. While it's on for a site, its blocks render in that site's pages (the fence's values escaped, settings at their defaults until changed), its permissions can be granted in the roles editor, its sidebar links show to those holding their permission, in the viewer's language from its translations, and its origins join that site's security policy. Switching it refreshes the site's cached pages.
- **PLUGIN-2** Settings are checked against their kind, choices and length when saved, and reach the plugin's blocks. An update that asks for more than the installed version (a permission, sidebar link or origin, or anything new for its code: a capability, host, event, route, check, schedule, tool, email recipient, admin screen, overview card or page section) is switched off on every site until someone switches it on again. Removing a plugin removes it and its settings from every site.
- **PLUGIN-3** A package holds only `plugin.json`, block templates (`blocks/<kind>.html`), translations (`lang/<locale>.json`) and, optionally, its code (`plugin.wasm`) and `signature.json`. It installs only if it's signed by a key in `PLUGINS_TRUSTED_KEYS` and its files match the signature, or `PLUGINS_ALLOW_UNSIGNED` is on and it has no signature. Every part of `plugin.json` is checked: its id, permission keys and block kinds can't be the core's or a module's, its `cms` range must include this version, links go to a path or an `https://` address, origins are `https://`, and unknown keys are refused. A block template fills in the fence's lines and the plugin's settings, always escaped, and keeps or drops sections by whether a value is set; it can't loop, output raw HTML or include anything, and the result is sanitized like the rest of the page. A refused package installs nothing.
- **PLUGIN-4** Staff with `plugins.install` upload, update and remove plugins, for every site; staff with `plugins.manage` see them, switch them on or off for the current site and change their settings there, but can't install or remove them. Other staff get `403` and guests are sent to sign in. All of it is in the audit log.
- **PLUGIN-5** A plugin is switched on per site: its origins join only the security policy of the sites it's on.
- **PLUGIN-6** AI assistants list plugins with their settings (`plugins_list`), change settings, checked as in the form (`plugins_configure`), and switch a plugin on or off for the current site (`plugins_switch`). A wrong value or an unknown plugin is an error.
- **PLUGIN-7** With `PLUGINS_ENABLED=false`, Admin → Plugins is a `404`.
- **PLUGIN-8** The example in `modules/plugins/examples/opening-notice` packs with `plugins:pack` (which warns that it's unsigned when no key is given), installs and renders its block, so it stays a working one to copy.
- **PLUGIN-9** A plugin's page lists where its code runs before it's switched on: capabilities, events, routes, scheduled runs and AI tools. The countdown example renders blocks that have no template, reports problems in drafts, answers JSON at `/plugins/<id>/…`, answers AI assistants through `plugins_call`, hears the page events it named from the queue on the page's site, and keeps records from its daily run. Removing a plugin deletes its code and records, and its addresses answer `404`.
- **PLUGIN-10** Every call runs in a fresh instance with a memory cap and a fuel and time budget. One that fails or runs out is logged and gives no answer (an empty block, no problems, a `503`), and the page around it still renders. Code uses only the capabilities and hosts it declared; anything else returns an error to the plugin (a `403` from its pages). Blocks and checks get no I/O. Its pages answer `404` while it's off, never see cookies or credentials, and may answer only JSON, plain text or CSV (HTML gets a `502`); page sections are sanitized. With `records` it keeps notes only about people who have an account, and with `write` it writes only while someone acts through it. A plugin keeps at most 100,000 records per site, so one that stores what visitors send can't fill the database (test `plugins_10`).
- **PLUGIN-11** Code is checked at upload: `plugin.wasm` needs a `code` section in `plugin.json`, and the reverse, and must be a WebAssembly component of `cms:plugin@1.x` with no other imports. Code runs only where `plugin.json` says (blocks without a template, draft checks, `/plugins/<id>/…`, page sections, admin screens, an overview card, AI tools, events, hourly or daily runs) and asks only for known capabilities: `records`, `content`, `people`, `http` (which must list its hosts, all public), `write`, `mail` (which must declare its kinds of recipient), `mail-anyone` (needed to email an address of its own choosing) and `defer`. An unknown capability, recipient kind or event, an event without the capability it needs, and a badly named tool are refused.
- **PLUGIN-12** A plugin's admin screens and overview card are JSON the admin draws as text with its own components; no plugin HTML or script runs in the admin. Its screens exist only while it's on, each needs its permission, and their forms and buttons only reach the plugin's own screens, which check what's sent. The card shows on the overview only while the plugin has something in it. Its page fields join the page form, checked like settings, and its page section shows under the pages where an editor turned it on. Records it keeps about a person are in that person's data export, and lose their link to them when the account is deleted.
- **PLUGIN-13** With `write`, code drafts pages as the staff member using it, by their role's rules: someone who can't create pages gets an error, a writer gets a draft by them, the same page is saved again rather than copied, and once it's live even a publisher's changes through the plugin wait for approval. It never publishes, and each write is in the audit log.
- **PLUGIN-14** What `npm run make:plugin` writes builds, packs, installs and works as it is: its block, its screen keeping notes, and its daily run.
- **PLUGIN-15** A plugin hears events about people (a message, a sign-up) only with the `people` capability; a package naming such an event without it isn't installed. It never sees the person's address or account id: each person is a token that works only for that plugin and site, for 30 days. Deleting the account forgets its tokens, and removing the plugin forgets the rest.
- **PLUGIN-16** A plugin emails only with the `mail` capability, to the kinds of recipient it declared (staff, the person an event is about, an audience), through the email module (suppressions, send log, unsubscribe links), within its limits per site: 200 an hour and 1,000 a day by default, which admins change on its page, and 5 a day per recipient. Its page shows whom it may email, its limits, and what it sent and had refused today. An address of its own choosing needs `mail-anyone`. A marketing template goes only to an audience of subscribers, and a transactional one never does. It can't send while a block renders or a check runs, or from its pages and page sections. Every refusal is logged. A call it puts off (`defer`) runs once when due, at most 30 days later, on the same site, and is dropped when the plugin is switched off there or removed. It can't email or put a call off while an admin screen or overview card is only shown, which a link from another site can do; a screen's form or button can (test `plugins_16`).
- **PLUGIN-17** A plugin built for the first version of the interface (`cms:plugin@1.0.0`) still installs and runs.
- **PLUGIN-18** The countdown example emails staff once on the day a date comes, however often its daily run goes.
- **PLUGIN-19** A call put off with data that names a person by token is in that person's data export, and is deleted with their account.
- **PLUGIN-20** The auto-email example (`modules/plugins/examples/auto-email`) sends a template by the rules staff set on its screen: to the person an event is about at once, to staff after a delay (skipping a suppressed address, which the send log records), and to newsletter subscribers in a post's language when it goes live, once even if it went live twice; a rule for posts ignores pages. A rule waits at most 30 days, one switched off sends nothing, and the overview card counts the rules on and what was sent.
- **PLUGIN-21** Each visitor may make 60 requests a minute to plugins' pages (`/plugins/<id>/…`), all plugins together, since each runs the plugin's code.
- **PLUGIN-22** An update must be newer than the installed version, and a signed plugin's update must be signed by the same key (an unsigned one is refused too). An update that changes a sidebar link's permission or moves an origin to another kind asks for approval again, like one that adds them.
- **PLUGIN-23** Plugin code can't learn which accounts exist without the `records` capability, events about people carry only an opaque person token (no account ID), its admin screens open only at plain paths (no `..`, `//` or encoded slashes), and a wildcard origin can't cover a shared suffix such as `*.co.uk` or `*.github.io`.

## Rate limits

These come from the `rate_limits` module; without it (or with `RATE_LIMITS_ENABLED=false`) only the limits built into the code apply ([the list](users-and-security.md#rate-limits)).

- **RATE-1** Staff with `rate_limits.manage` set how many requests each visitor may make to an address a minute, an hour or a day. A signed-in person is counted on their own, and others by IP address; over the limit they get `429 Too Many Requests` with `Retry-After` until the period frees up. Adding, changing and removing limits is in the audit log.
- **RATE-2** Only staff with `rate_limits.manage` (and the admin's usual guards) see or change the limits.
- **RATE-3** A limit covers one address (`/contact`), an address and everything under it (`/blog/*`) or the whole site (`/*`), for all requests, reading (`GET`, `HEAD`) or sending (everything else). A request meets only the most specific limit that covers it: an exact address before a pattern, a longer pattern before a shorter one, one for its kind of request before one for all. Paths are matched decoded (`/%62log` is `/blog`), with repeated slashes as one and without their query string or trailing slash, and limits belong to their site.
- **RATE-4** A limit must be a path on the site, allow 1 to 100,000 requests a minute, hour or day, and be the only one for its address and kind of request. `/blog*` and `/blog/` are saved as `/blog/*` and `/blog`.
- **RATE-5** No limit applies to the admin, the API (`/api`, which has its own limits) or to what pages need to load and stay connected (`/build`, `/storage`, `/img`, `/icons`, `/broadcasting`, `/up`, `/health`, `/sw.js`, `/favicon.ico`), and a limit can't be saved for only those.
- **RATE-6** Changes apply at once on the server that saved them, and within 10 seconds on others. Changing a limit starts everyone's count for it afresh.
- **RATE-7** With the module switched off, no limit applies and its screen isn't served.

## Response cache

These come from the `response_cache` module; without it (or with `RESPONSE_CACHE_ENABLED=false`) every page is built for every visit. See [the guide](features/response-cache.md).

- **CACHE-1** Once staff turn the cache on and choose a route, a guest's first `GET` of one of its pages builds the page and keeps it, and later visits get the kept copy with the same headers. The `X-Response-Cache` header says `miss` or `hit`. A request for another host gets a copy of its own.
- **CACHE-2** A write to a table a page may show empties the cache of every site when its transaction commits, or at once outside one. A write that rolls back empties nothing. A schema change empties it at the next request.
- **CACHE-3** A save in the admin shows on the very next visit: the server counts its own changes before it answers.
- **CACHE-4** Writes to tables no page shows (sessions, the cache, jobs, the audit log, and the tables each module lists with `traffic_tables`, such as page views and the 404 log) don't empty it.
- **CACHE-5** Signed-in people, and a visitor shown a message or validation errors from the previous request, always get a page built for them, and it isn't kept.
- **CACHE-6** Only the routes a site chose are cached, and only addresses whose query parameters are all allowed (`page` by default), each value with its own copy. A response that isn't `200 OK` is never kept, and with the cache turned off nothing is served from it.
- **CACHE-7** Inertia visits and partial reloads are kept apart from full pages and from each other.
- **CACHE-8** A cached page carries the script nonce of the request it's sent for, never the one it was built with.
- **CACHE-9** A change of a site's content version (a scheduled page going live) empties that site's cache.
- **CACHE-10** Visitors who see different feature flags or experiment groups get their own copies (`Module::page_variant`).
- **CACHE-11** Only staff with `response_cache.manage` (and the admin's usual guards) see or change the rules; saving them or pressing **Empty the cache** empties the site's cache. Both are in the audit log.
- **CACHE-12** Rules are refused when a route doesn't start with `/` or is in the admin, a parameter isn't a plain name, the lifetime isn't 1 minute to a week, or the page limit isn't 10 to 100,000. Every problem shows at once, and live validation asks the same.
- **CACHE-13** With the module switched off, nothing is cached and its screen isn't served.
- **CACHE-14** Every table left out of the count exists, so a misspelt one can't leave the real one counted.
- **CACHE-15** A page is built again once its lifetime is over, however quiet the site, and no more pages are kept for one version of the data than the site allows.
- **CACHE-16** *(design)* A response is kept only when it's the same for every guest: no cookie, not marked `private` or `no-store`, a known length of at most 2 MB, and a content type. Tested beside the code (`serve.rs`).

## Examples

- **EX-0** *(design)* The examples are a module (`modules/examples`): with it removed (`npm run module:remove examples`), the app builds and its tests pass without them. CI checks this.
- **EX-1** The example pages exist only when `EXAMPLES_ENABLED` is on: otherwise `/examples` and `/admin/examples/*` return `404` and the admin shows no Examples link. The admin examples are for staff only, like the rest of the admin.
- **EX-2** Example channels: only staff may listen on `examples` or join `examples.lobby` and `examples.chat`. Anything sent to the public `announcements` channel reaches every visitor of `/examples`.
- **EX-3** *(design)* The examples change nothing but their own data in the cache (the click counter and the chat's last 50 messages): the form example validates and saves nothing.
- **EX-4** A chat message (up to 500 characters) is kept in the room's history and reaches everyone else in the room at once; the sender's own tab isn't sent a copy. Typing indicators go browser to browser and are never stored.

## Admin safety

- **ADMIN-1** An admin can't remove their own admin role, suspend themselves, or delete themselves, so there's always at least one admin who can log in.
- **ADMIN-2** Setting a new password for another user signs that user out everywhere.
- **ADMIN-4** The admin's command palette (Ctrl+K / ⌘K) lists the screens the user may open, a few common actions, and pages whose title or slug matches what they type (`/admin/page-search`, from the pages module's `commands.ts`), which only people who may see the pages list can search; trashed pages aren't listed.
- **ADMIN-5** *(design)* Admin forms ask before leaving with unsaved changes, whether by a link, back/forward or closing the tab; saving resets that. Media uploads accept several files at once, dropped or chosen, each checked like a single upload.
- **ADMIN-3** *(design)* The first admin is created from the command line (`user:create-admin`), never through a web form.

## Editing locks

- **LOCK-1** Opening a page's or entry's editor claims a soft lock on it. Someone else who opens it sees who is editing and a read-only form, and can't save until they choose "Take over". With the `co_editing` module and live updates, a page's original is shared instead (COEDIT-1); entries and translations keep the lock.
- **LOCK-2** Taking over tells the previous editor at once (`PageLockTaken` on the page's presence channel). Their form keeps its text so they can copy it, but it can't be saved until they take the lock back.
- **LOCK-3** The open editor renews its lock every 30 seconds while its user is active. A lock with no renewal for 90 seconds (the user left, closed the tab or was idle for 5 minutes) lapses and anyone may claim it. Leaving the editor lets go at once.
- **LOCK-4** A save carries the `updated_at` the form was loaded with. If the page was saved since, the save is refused with a validation error, so no one silently overwrites someone else's work.
- **LOCK-5** Only people who may edit the page can claim, renew or take over its lock, or join its presence channel.

## Co-editing

- **COEDIT-1** With the `co_editing` module on and live updates working, a page's editor joins the page's shared document instead of claiming its lock. Other content types, and every page when the module is off or live updates aren't, keep the lock (test `co_editing_1`).
- **COEDIT-2** The first editor in starts the document from the saved page; others wait for it. A start made from a version that's no longer the saved one, or by someone who didn't claim it, is refused, and a page someone holds the lock of isn't shared until they leave (test `co_editing_2`).
- **COEDIT-3** Changes are taken only from people who may edit the page, only when they're valid Yjs updates within 256 KB and the document stays within 2 MB, and are passed on to the others on the page's presence channel. A browser that missed some gets only what it lacks (test `co_editing_3`). An update or state vector whose leading count is larger than its own length is refused before it is decoded, so a few bytes can't make the server set aside gigabytes (test `counts_bigger_than_the_bytes_are_refused_before_decoding`).
- **COEDIT-4** While a writer (a role that can't publish pages) has changes in the document that aren't live, a publisher's save that would put the page live is refused until they choose **Publish anyway**, which the audit log records as approving the writer's changes. A writer's own save is sent for approval (test `co_editing_4`). A writer who starts the document counts as having changed it, since the server can't read it to see that it's the saved page (test `co_editing_4_a_writer_who_starts_the_document_counts_as_a_writer`).
- **COEDIT-5** A save from the document is checked against the version the document was last saved as, so a page saved some other way meanwhile isn't overwritten (test `co_editing_5`).
- **COEDIT-6** Discarding the document's unsaved work ends it for everyone in it, is in the audit log, and the next one to open the page starts from the saved version (test `co_editing_6`).
- **COEDIT-7** Documents nobody has changed for 14 days are deleted daily with their unsaved work (test `co_editing_7`).

## Sites

- **SITE-1** Each request belongs to one site: the admin panel to the site chosen with the switcher, everything else to the site whose host names include the request's host, or the default site. A single-site installation needs no setup.
- **SITE-2** Pages, entries, menu links and settings belong to one site. Another site's rows can't be listed, opened, changed or deleted, including by naming their ID in the URL; such requests get `404`.
- **SITE-3** New pages and menu links belong to the site they were created on.
- **SITE-4** People switch only to sites they work on (staff there, by their role everywhere or a role for that site); admins work on every site. Switching keeps them in the same section (from a page's editor, the other site's pages), and asks first when a form has unsaved changes.
- **SITE-5** What's shared by the whole installation needs its permission on every site: the email provider (`settings.manage`), the bounce and MJML compiler settings (`email.manage`), backups and failed jobs (`system.manage`), installing, updating and removing plugins (`plugins.install`), and editing or deleting roles (`roles.manage`). A role given for one site gives none of these. Creating a user asks for the password, as other changes to accounts do.
- **SITE-6** Media, media folders and imports belong to a site like pages do: another site's (named by ID) get `404` before anything on disk or in the library changes, and the pages list shows only this site's waiting changes.
- **SITE-7** Outside local development and tests, a request for a host that isn't the installation's own (`APP_URL`'s, `SITE_URL`'s, `ADMIN_URL`'s, a site's, or one in `APP_HOSTS`) gets `400`, so a forged `Host` header can't put another domain in links built from the request. `/up` and `/health` answer any host.

## Validation

- **VAL-1** *(design)* Each form's rules live in exactly one place: its Rust input struct.
- **VAL-2** Forms that opt in to live validation (Precognition) get errors only for the fields being validated, and nothing is saved during a live check.
- **VAL-3** Live validation also runs authorization, so a user who can't submit a form can't probe it either.
