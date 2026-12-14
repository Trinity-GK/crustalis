# Sessions and devices

Each person can see where they're signed in (browser, IP address and last activity) and sign out a device they don't recognise, or every device but this one.

## In the admin

The page is **Settings → Sessions and devices** on the site (`/settings/sessions`), and **My account → Sessions** in the admin. Both list every session of yours in the `sessions` table, so a staff member sees their site and admin sessions on either page (the 50 most recent).

**Sign out one device.** Press **Sign out** on its row. This asks for your password if you haven't confirmed it in the last three hours ([Sudo mode](sudo-mode.md)), and also ends that device's "remember me" cookie.

**Sign out everywhere else.** Press **Sign out other devices**, enter your **Current password** and confirm with **Sign out everywhere else**. Every other browser and app needs the password again.

**This device** marks the session you're using.

Other things sign you out elsewhere by themselves: changing your password, turning on two-factor authentication, an admin setting a new password for you, and being suspended.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `SESSION_DRIVER` | `database` | The list reads the `sessions` table, so it needs the database driver. Use the database (or Redis for the rest) with more than one server, never `file` |
| `SESSION_LIFETIME` | `120` | Minutes of inactivity before a session ends |
| `SESSION_ENCRYPT`, `SESSION_COOKIE` | | Encryption, and the cookie name (give the site and admin different names) |

## For developers

The handlers are the accounts module's, in [modules/accounts/src/settings/browser_sessions.rs](../../modules/accounts/src/settings/browser_sessions.rs): `GET /settings/sessions`, `DELETE /settings/sessions` (all others, with `current_password`) and `DELETE /settings/sessions/{id}` (one, behind `require_password`). The browser never sees a real session ID: each row carries a SHA-256 of it, and `{id}` is that hash.

Signing out is recorded in the [audit log](audit-log.md) (`auth.session_revoked`, `auth.other_devices_logout`), from the `SessionRevoked` and `OtherDeviceLogout` events in [src/events/mod.rs](../../src/events/mod.rs). A module can listen for them like any other event ([Events and listeners](events-and-listeners.md)).

```rust
use laravel::event::{Event, listener};
use cms_kernel::events::OtherDeviceLogout;

#[listener]
pub async fn note_sign_out(event: Event<OtherDeviceLogout>) {
    tracing::info!(user = event.user_id, "signed out of other devices");
}
```

## Limits and gotchas

- The site and admin use separate cookies, so signing out on one doesn't sign you out of the other, unless you sign out that session from the list.
- Session details (device, IP) are what the browser and proxy report. Set `TRUSTED_PROXIES` behind a load balancer, or every session shows the balancer's address.
- API tokens and AI assistant connections aren't sessions. They're listed and revoked on their own pages ([API](api.md), [AI assistants](mcp.md)); changing your password revokes them too.
- Not available while an admin is viewing the site as you.

## See also

- [Users and security](../users-and-security.md#sessions-and-devices) and the SESS rules in [Business rules](../business-rules.md#sessions-and-devices)
- [Configuration](../configuration.md#cache-sessions-queue)
