# Sudo mode

Sensitive actions ask for your password again, even when you're signed in, so an unattended browser or a stolen session can't do lasting damage. A confirmation lasts three hours.

## In the admin

When you start a sensitive action without a recent confirmation, you land on **Confirm your password**. Enter it and press **Confirm**; you go back to where you were and can repeat the action. You aren't asked again for three hours.

Actions that ask:

- Under **Admin → Users**: changing a user's role, password or suspension, deleting a user, **Reset 2FA**, **Sign in as this user**.
- Under **Admin → Reports**: **Suspend the author**.
- Under **Admin → Roles**: creating, editing and deleting roles.
- Under **Admin → System**: **Back up now** and downloading a backup.
- **Admin → Webhooks** and **Admin → Scripts**: adding, changing and removing them, and viewing a webhook's secret.
- Your own account: **Passkeys**, downloading your data, signing out one other device, creating API tokens and AI assistant tokens.

## Settings

None. The three hours are fixed in the code.

## For developers

Put `require_password` on any route that should ask ([src/http/middleware/mod.rs](../../src/http/middleware/mod.rs)):

```rust
use cms_kernel::http::middleware::require_password;

route
    .delete("/users/{user}", admin::users::destroy)
    .middleware(require_password);

// Combined with other middleware:
route
    .put("/users/{user}", admin::users::update)
    .middleware((require_password, precognitive));
```

Without a recent confirmation, browsers are redirected to `/confirm-password` and back afterwards (only to a path on this site). JSON requests get `423 Locked` instead, so a script knows to ask. A live-validation (Precognition) request gets an empty success and the handler never runs.

Tests pretend the password was just confirmed with `sudo()`:

```rust
use app::testing::sudo;

app.delete(format!("/admin/users/{}", user.id))
    .acting_as(&admin)
    .header("accept", "application/json")
    .await
    .assert_status(423);

app.delete(format!("/admin/users/{}", user.id))
    .acting_as(&admin)
    .with_session(sudo())
    .await
    .assert_redirect();
```

## Limits and gotchas

- The confirmation is per session and per service: confirming on the site doesn't count in the admin.
- Signing in doesn't count as a confirmation, even with a password: only `/confirm-password` sets it, so the first sensitive action always asks.
- `/confirm-password` allows 6 tries a minute.

## See also

- [Users and security](../users-and-security.md#sudo-mode) and the SUDO rules in [Business rules](../business-rules.md#sensitive-actions-password-confirmation)
- [src/http/handlers/password_confirmations.rs](../../src/http/handlers/password_confirmations.rs), [tests/kernel/platform.rs](../../tests/kernel/platform.rs)
