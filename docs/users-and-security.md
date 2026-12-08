# Users and security

## Accounts

- Sign-up (turn off with `REGISTRATION_ENABLED=false`), sign-in, password reset, email verification fields, profile and password settings.
- Bot protection on public forms: a honeypot field and a minimum fill time.
- The first admin is created on the command line: `user:create-admin`.
- Suspended users are signed out on their next request.

## Two-factor authentication

TOTP (any authenticator app) with 8 single-use recovery codes. Codes can't be reused inside their 30-second window, challenges expire after 5 minutes and lock after 5 wrong codes, and secrets are encrypted with `APP_KEY`. Staff must enable it before opening the admin (`REQUIRE_STAFF_2FA`, on by default). Admins can reset another user's 2FA.

## Roles and permissions

Roles are database records holding a list of permissions. `user`, `editor` and `admin` are built in; admins add more at `/admin/roles`.

| Permission | Allows |
| --- | --- |
| `admin.access` | Open the admin panel |
| `pages.view`, `pages.create`, `pages.edit`, `pages.publish`, `pages.delete` | Page work; without `publish`, edits to live pages need approval |
| `media.manage` | Media library |
| `users.manage`, `roles.manage` | Users and roles |
| `users.impersonate` | View the site as a customer |
| `menus.manage` | The site's main and footer menus |
| `messages.read` | The contact form inbox |
| `settings.manage` | Site settings |
| `audit.view` | Audit log |
| `system.manage` | Failed jobs and backups |

The server checks every action (route middleware plus `#[policy]` structs); the frontend's `auth.can` only hides buttons. An admin can't remove their own admin role, suspend or delete themselves.

## Sudo mode

Sensitive actions (changing another user's role, password or suspension, deleting users, resetting 2FA, signing in as someone, editing roles, backups, API tokens) need the password confirmed within 3 hours. Browsers go to `/confirm-password` and back; JSON clients get `423`.

## Signing in as a customer

Admins can view the site as a customer (impersonation) to help with support. A banner shows it; the session ends if the admin loses the right, and account settings are blocked while impersonating.

## Sessions and devices

`/settings/sessions` lists signed-in devices and signs out one or all others. Changing a password signs out other devices and revokes API tokens.

## API tokens

Customers create personal tokens at `/settings/api-tokens` (shown once, stored as SHA-256, optional expiry, `profile:read` / `pages:read` abilities). Requests to `/api` send `Authorization: Bearer cms_…`.

## Audit log

Sign-ins, failures, lockouts, 2FA events and every admin change are recorded with who, what and the client IP (`/admin/audit`, kept a year). Entries are stored in English and shown in the viewer's language.

## HTTP hardening

- Content security policy with per-request script nonces outside debug mode; the site allows no inline styles (Nuxt UI needs them in the admin). CDN, media and WebSocket origins are added from config.
- `X-Frame-Options: DENY`, `Referrer-Policy`, `Permissions-Policy`, COOP; HSTS when `APP_URL` is HTTPS.
- CSRF protection, encrypted sessions, HttpOnly cookies; separate cookie names per service.
- Rate limits on sign-in, sign-up, resets, 2FA, uploads and example endpoints.
- `TRUSTED_PROXIES` decides whose `X-Forwarded-For` is believed.
