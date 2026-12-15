# Users and security

## Accounts

The kernel signs people in and keeps their accounts, roles and permissions, along with email verification, password confirmation and two-factor setup. Signing up, resetting a forgotten password, the profile, password, sessions and data pages, the user and role screens, resetting someone's two-factor and viewing the site as a customer are the [accounts module](modules/accounts.md)'s, which the `blog` and `site` presets install.

- Sign-up (turn off with `REGISTRATION_ENABLED=false`), sign-in, password reset, profile and password settings.
- **Email verification:** new accounts get a signed link (60 minutes) and confirm it before the dashboard, API tokens or the admin panel (`REQUIRE_EMAIL_VERIFICATION`, on by default). Changing the address asks again, and the old address is told about the change.
- **Breached passwords:** new passwords are checked against Have I Been Pwned with k-anonymity: only the first five characters of the password's SHA-1 hash leave the server, and the padded reply is searched locally (`PASSWORD_BREACH_CHECK`). If the service doesn't answer within 3 seconds, the password is accepted.
- **Your data:** Settings → Your data downloads everything kept about the person as JSON (after a password confirmation) or deletes the account with its sessions and tokens, and what modules and plugins keep about them (contact messages, comments, a newsletter subscription, plugin records about them). Pages they wrote stay, without an author; the last admin can't delete themselves.
- **Other ways to sign in:** a one-time link by email (15 minutes, used by pressing a button so mail scanners can't spend it; `MAGIC_LINKS_ENABLED`, the magic_links module), Google, GitHub or Microsoft accounts (`SOCIAL_PROVIDERS`, the social_login module), and passkeys (below). A linked account must share a *confirmed* email address; linking one to an account whose address was never confirmed removes that account's password, so whoever signed up with someone else's address first loses access. Authenticator-app 2FA still applies to email links and linked accounts.
- Bot protection on public forms: a honeypot field and a minimum fill time. Optionally Cloudflare Turnstile on sign-up and the contact form (`TURNSTILE_SITE_KEY` and `TURNSTILE_SECRET_KEY`); the site's content security policy then allows its frame.
- The first admin is created on the command line: `user:create-admin`.
- Suspended users are signed out on their next request.
- **Service accounts** (the API's integrations) can't sign in by any means, are signed out if they somehow have a session, can't be impersonated and get no staff notices. Users marks them "Service account".
- Changing the password, signing out other devices or turning on 2FA revokes the person's API tokens and AI assistant connections too (the `SignedOutElsewhere` event).
- **Known trade-off:** sign-up says when an address already has an account, as most sites do, so someone can learn whether an address is registered. Sign-in, password reset and email sign-in links never say; sign-up is limited to 10 an hour per address and needs the bot checks above.

## Two-factor authentication

TOTP (any authenticator app) with 8 single-use recovery codes. Codes can't be reused inside their 30-second window, challenges expire after 5 minutes and lock after 5 wrong codes, and secrets are encrypted with `APP_KEY`. Staff must enable it before opening the admin (`REQUIRE_STAFF_2FA`, on by default). Admins can reset another user's 2FA.

## Passkeys

Settings → Passkeys adds a passkey (Face ID, Touch ID, Windows Hello, an Android phone or a security key) after a password confirmation; "Sign in with a passkey" on the login page then signs in without a password. Only the public key is stored, the browser only offers it on this site's own domain, and user verification (fingerprint, face or PIN) is required, so a passkey sign-in counts as two factors and skips the authenticator-app code. With `REQUIRE_STAFF_2FA`, staff who sign in with a passkey have their second factor; a password-only sign-in still needs an authenticator app before the admin opens.

The relying party is the service's own `APP_URL`, never the request's `Host` header (a phishing proxy could set that). Browsers refuse IP addresses, so passkeys are hidden when `APP_URL` is like `http://127.0.0.1:8000`; use `http://localhost:8000` locally. Site and admin are separate relying parties: a passkey made on one isn't offered on the other.

## Roles and permissions

Roles are database records holding a list of permissions. `user`, `editor` and `admin` are built in; admins add more at `/admin/roles`.

| Permission | Allows |
| --- | --- |
| `admin.access` | Open the admin panel |
| `pages.view`, `pages.create`, `pages.edit`, `pages.publish`, `pages.delete` | Page work; without `publish`, edits to live pages need approval (the `pages` module) |
| `posts.view`, `posts.create`, `posts.edit`, `posts.publish`, `posts.delete` | The same for posts (the `pages` module; see [Content types](content-types.md)) |
| `media.manage` | The media library (the `media` module) |
| `users.manage`, `roles.manage` | Users and roles |
| `users.impersonate` | View the site as a customer |
| `menus.manage` | The site's main and footer menus (the `menus` module) |
| `contact.read` | The contact form inbox (the `contact` module) |
| `settings.manage` | Site settings |
| `globals.edit` | Fill in the site's globals in Admin → Globals |
| `content_model.manage` | Define content types and globals in Admin → Content model; each defined type adds `content.{key}.view`, `.create`, `.edit`, `.publish` and `.delete` |
| `audit.view` | Audit log |
| `csp_reports.view` | Content-Security-Policy violation reports (the `csp_reports` module) |
| `system.manage` | Failed jobs and backups |
| `analytics.view` | The "Site visits" card on the overview (the `analytics` module) |
| `comments.moderate` | The comment moderation queue, and an email about each new comment (the `comments` module) |
| `forms.manage` | Admin → Forms (the `forms` module) |
| `email.templates` | Writing, previewing and restoring email templates and the site's email style (the `email` module) |
| `email.manage` | The sending log, suppressions, bounce settings and the MJML compiler (the `email` module) |
| `newsletter.manage` | Newsletter subscribers and campaigns (the `newsletter` module) |
| `newsletter.export` | Importing and exporting subscribers, on top of `newsletter.manage` (the `newsletter` module) |
| `rate_limits.manage` | Admin → Settings → Rate limits (the `rate_limits` module) |
| `redirects.manage` | Redirects and the 404 log (the `redirects` module) |
| `plugins.manage` | Switching plugins on and off for a site, and their settings (the `plugins` module) |
| `plugins.install` | Installing and removing plugins on every site (the `plugins` module) |
| `import.content` | Importing from WordPress and Markdown (the `import` module) |
| `examples.announce` | Sending example announcements to the public site (the `examples` module) |

The server checks every action (route middleware plus `#[policy]` structs); the frontend's `auth.can` only hides buttons. An admin can't remove their own admin role, suspend or delete themselves.

## Sudo mode

Sensitive actions (changing another user's role, password or suspension, deleting users, resetting 2FA, signing in as someone, editing roles, backups, API tokens) need the password confirmed within 3 hours. Browsers go to `/confirm-password` and back (**Cancel** returns to the page before, and **Forgot password?** leads to a reset link); JSON clients get `423`. Screens whose saving needs the confirmation (users, roles, sites, the email provider, bounce settings, third-party scripts, new webhooks, the API settings, System and Your data) ask for it when they open, so nothing typed is lost on the way and the downloads on them (backups, the data export) aren't interrupted.

## Signing in as a customer

Admins can view the site as a customer (impersonation) to help with support. A banner shows it; the session ends after `IMPERSONATION_MINUTES` (60) or as soon as the admin loses the right, and account settings are blocked while impersonating.

## Sessions and devices

`/settings/sessions` lists signed-in devices and signs out one or all others. Changing a password signs out other devices and revokes API tokens.

## API tokens

The `api` module (installed by default; off with `API_ENABLED=false`) adds the headless API. People create personal tokens at `/settings/api-tokens`: shown once, stored as SHA-256, working only on the site they were made on, with scopes such as `profile:read` and `pages:read` and an optional expiry. Requests to `/api/v1` send `Authorization: Bearer cms_…`. The API writes nothing until staff with `api.manage` turn writing on under Admin → Settings → API, for the resources and roles they choose; tokens that write must expire, and a scope works only while its owner's role still allows it. Writes go through the same checks, approvals and locks as the admin's editor, are audit-logged with the token's name, and a token without `pages:publish` can't change what visitors see. Staff there see and can revoke every token that works on their site, and register the apps others use: people connect one on a consent screen (OAuth 2.1 with PKCE, from the `oauth` module), for no more than they could put on a token of their own, and disconnect it under Settings → API tokens. Only apps staff registered on the site use the API. Integrations, for a server rather than a person (an import, a sync), are made there too: each is a service account with a role on its site and one token that must expire, optionally only from listed addresses, which staff rotate or remove. See [API](features/api.md) and [Apps and sign-in](features/oauth.md).

## AI assistants

The `mcp` module lets staff connect AI assistants (MCP clients) with OAuth or a personal token. An assistant works as its person, with that person's permissions, and can be limited to reading. See [ai-assistants.md](ai-assistants.md).

## Audit log

Sign-ins, failures, lockouts, 2FA events and every admin change are recorded with who, what and the client IP (`/admin/audit`, kept a year). Entries are stored in English and shown in the viewer's language.

## HTTP hardening

- Content security policy with per-request script nonces outside debug mode; the site allows no inline styles (Nuxt UI needs them in the admin). CDN, media and WebSocket origins are added from config.
- CSP violation reports (the `csp_reports` module): the policy names `/csp-reports` on each service (`report-to` through `Reporting-Endpoints`, plus `report-uri` for older browsers). The endpoint takes `application/csp-report` and `application/reports+json`, needs no session or CSRF token, accepts 32 KB and 30 requests a minute per client, and keeps counts per directive, blocked origin and page path: no IP address, query string or full blocked URL. Staff with `csp_reports.view` read them at `/admin/csp-reports`; `csp-reports:prune` deletes those not seen for 30 days.
- `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy`, COOP; HSTS when `APP_URL` is HTTPS.
- CSRF protection, encrypted sessions, HttpOnly cookies; separate cookie names per service.
- Rate limits on every form and endpoint that sends mail, signs in, writes or costs work; see [Rate limits](#rate-limits) below.
- `TRUSTED_PROXIES` decides whose `X-Forwarded-For` is believed.
- Outside local development, requests for a host that isn't the installation's own (`APP_URL`'s, `SITE_URL`'s, `ADMIN_URL`'s, a site's, or one in `APP_HOSTS`) get `400`, so a forged `Host` header can't put another domain in a link built from the request. Reset and sign-in links are built on the installation's own address either way: `ADMIN_URL` for those asked for on the admin, the site's otherwise.
- `APP_DEBUG=true` turns the Content-Security-Policy off (Vite's dev server needs inline styles and its own websocket) and shows stack traces; in production it's flagged at startup and by `cms:doctor`.

## Rate limits

Each limit counts every signed-in person on their own, and every visitor who isn't signed in by their IP address (`TRUSTED_PROXIES` decides which address that is). Over the limit, the request is answered `429 Too Many Requests` with a `Retry-After` header and isn't handled; the count frees up as the period passes. The counts are kept in the cache store, so with several servers use a shared one (`CACHE_STORE=redis` or `database`).

Staff add their own limits on any public address under Admin → Settings → Rate limits (the `rate_limits` module, [Rate limits](features/rate-limits.md)). These are the ones built into the code:

| Requests | Limit |
| --- | --- |
| **Signing in and accounts** | |
| Signing in with a password (`/login`) | 10 a minute |
| Signing in with a passkey | 20 a minute |
| Two-factor codes (`/two-factor-challenge`) | 10 a minute |
| Signing up (`/register`) | 10 an hour |
| Asking for a password reset link (`/forgot-password`) | 3 a minute |
| Setting a new password from the link (`/reset-password`) | 5 a minute |
| Resending and following the email verification link | 6 a minute each |
| Confirming the password before a sensitive change | 6 a minute |
| Saving the profile, the password or the sessions list | 6 a minute each |
| Account choices, two-factor settings, passkeys | 10 a minute each |
| Exporting the account | 3 a minute |
| Deleting the account | 6 a minute |
| Signing in as another person (impersonating) | 10 a minute |
| Magic sign-in links: asking for one, using one (`magic_links`) | 3 and 10 a minute |
| Social sign-in (`social_login`) | 20 a minute |
| **Public forms and pages** | |
| Contact form (`contact`), form entries (`forms`), comments (`comments`), newsletter sign-up (`newsletter`) | 5 a minute each |
| Newsletter confirmation and unsubscribing, email unsubscribing, cookie choices | 10 a minute each |
| Search (`search`) | 60 a minute |
| Preview links (`previews`) | 60 a minute |
| Plugins' pages, `/plugins/<id>/…`, all plugins together (`plugins`) | 60 a minute |
| Share images (`og_images`) and the web app manifest (`web_app`) | 60 a minute |
| Resized images (`/img`) | 300 a minute |
| The health check (`/health`) | 60 a minute |
| CSP violation reports (`csp_reports`) | 30 a minute |
| Email open and click tracking (`email`) | 600 a minute |
| Email providers' webhooks (`email`) | 300 a minute |
| **The admin** | |
| Page locks while editing | 30 a minute |
| Markdown previews and content checks | 120 a minute each |
| Uploading media | 30 a minute |
| Checking the mail domain, sending a test email | 20 and 5 a minute |
| Starting a backup | 2 a minute |
| Starting an import (`import`), a link check (`link_checker`) | 10 and 2 a minute |
| Compiling and previewing email templates (`email`) | 10 and 120 a minute |
| Pinging a webhook (`webhooks`) | 6 a minute |
| Notification hooks (`notifications`) | 10 a minute |
| **The API and AI assistants** | |
| The REST API (`api`): per token, and per address | 60 and 120 a minute |
| Making a personal API token | 6 a minute |
| The MCP server (`mcp`) | 600 a minute |
| Its OAuth: registering an app, tokens, revoking, consent | 60 an hour, then 120, 60 and 10 a minute |
| Making a personal assistant token | 6 a minute |
| **The examples** (`examples`, off until `EXAMPLES_ENABLED=true`) | |
| Clicks, messages, chat | 60, 30 and 30 a minute |
