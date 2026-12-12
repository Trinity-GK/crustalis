# Users and security

## Accounts

- Sign-up (turn off with `REGISTRATION_ENABLED=false`), sign-in, password reset, profile and password settings.
- **Email verification:** new accounts get a signed link (60 minutes) and confirm it before the dashboard, API tokens or the admin panel (`REQUIRE_EMAIL_VERIFICATION`, on by default). Changing the address asks again, and the old address is told about the change.
- **Breached passwords:** new passwords are checked against Have I Been Pwned with k-anonymity: only the first five characters of the password's SHA-1 hash leave the server, and the padded reply is searched locally (`PASSWORD_BREACH_CHECK`). If the service doesn't answer within 3 seconds, the password is accepted.
- **Your data:** Settings → Your data downloads everything kept about the person as JSON (after a password confirmation) or deletes the account with its sessions and tokens, and what modules and plugins keep about them (contact messages, comments, a newsletter subscription, plugin records about them). Pages they wrote stay, without an author; the last admin can't delete themselves.
- **Other ways to sign in:** a one-time link by email (15 minutes, used by pressing a button so mail scanners can't spend it; `MAGIC_LINKS_ENABLED`, the magic_links module), Google, GitHub or Microsoft accounts (`SOCIAL_PROVIDERS`, the social_login module), and passkeys (below). A linked account must share a *confirmed* email address; linking one to an account whose address was never confirmed removes that account's password, so whoever signed up with someone else's address first loses access. Authenticator-app 2FA still applies to email links and linked accounts.
- Bot protection on public forms: a honeypot field and a minimum fill time. Optionally Cloudflare Turnstile on sign-up and the contact form (`TURNSTILE_SITE_KEY` and `TURNSTILE_SECRET_KEY`); the site's content security policy then allows its frame.
- The first admin is created on the command line: `user:create-admin`.
- Suspended users are signed out on their next request.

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
| `pages.view`, `pages.create`, `pages.edit`, `pages.publish`, `pages.delete` | Page work; without `publish`, edits to live pages need approval |
| `posts.view`, `posts.create`, `posts.edit`, `posts.publish`, `posts.delete` | The same for posts (see [Content types](content-types.md)) |
| `media.manage` | Media library |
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
| `redirects.manage` | Redirects and the 404 log (the `redirects` module) |
| `plugins.manage` | Switching plugins on and off for a site, and their settings (the `plugins` module) |
| `plugins.install` | Installing and removing plugins on every site (the `plugins` module) |
| `import.content` | Importing from WordPress and Markdown (the `import` module) |
| `examples.announce` | Sending example announcements to the public site (the `examples` module) |

The server checks every action (route middleware plus `#[policy]` structs); the frontend's `auth.can` only hides buttons. An admin can't remove their own admin role, suspend or delete themselves.

## Sudo mode

Sensitive actions (changing another user's role, password or suspension, deleting users, resetting 2FA, signing in as someone, editing roles, backups, API tokens) need the password confirmed within 3 hours. Browsers go to `/confirm-password` and back; JSON clients get `423`.

## Signing in as a customer

Admins can view the site as a customer (impersonation) to help with support. A banner shows it; the session ends after `IMPERSONATION_MINUTES` (60) or as soon as the admin loses the right, and account settings are blocked while impersonating.

## Sessions and devices

`/settings/sessions` lists signed-in devices and signs out one or all others. Changing a password signs out other devices and revokes API tokens.

## API tokens

The `api` module (installed by default; off with `API_ENABLED=false`) adds the headless API. Customers create personal tokens at `/settings/api-tokens` (shown once, stored as SHA-256, optional expiry, `profile:read` / `pages:read` abilities). Requests to `/api` send `Authorization: Bearer cms_…`.

## AI assistants

The `mcp` module lets staff connect AI assistants (MCP clients) with OAuth or a personal token. An assistant works as its person, with that person's permissions, and can be limited to reading. See [ai-assistants.md](ai-assistants.md).

## Audit log

Sign-ins, failures, lockouts, 2FA events and every admin change are recorded with who, what and the client IP (`/admin/audit`, kept a year). Entries are stored in English and shown in the viewer's language.

## HTTP hardening

- Content security policy with per-request script nonces outside debug mode; the site allows no inline styles (Nuxt UI needs them in the admin). CDN, media and WebSocket origins are added from config.
- CSP violation reports (the `csp_reports` module): the policy names `/csp-reports` on each service (`report-to` through `Reporting-Endpoints`, plus `report-uri` for older browsers). The endpoint takes `application/csp-report` and `application/reports+json`, needs no session or CSRF token, accepts 32 KB and 30 requests a minute per client, and keeps counts per directive, blocked origin and page path: no IP address, query string or full blocked URL. Staff with `csp_reports.view` read them at `/admin/csp-reports`; `csp-reports:prune` deletes those not seen for 30 days.
- `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy`, COOP; HSTS when `APP_URL` is HTTPS.
- CSRF protection, encrypted sessions, HttpOnly cookies; separate cookie names per service.
- Rate limits on sign-in, sign-up, resets, 2FA, uploads and example endpoints.
- `TRUSTED_PROXIES` decides whose `X-Forwarded-For` is believed.
