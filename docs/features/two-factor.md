# Two-factor authentication

Two-factor authentication (2FA) asks for a 6-digit code from an authenticator app after the password. Anyone can turn it on; staff must, before the admin opens. A [passkey](passkeys.md) counts as two factors on its own.

## In the admin

The page is **Settings → Two-factor authentication** on the site, and **My account → Two-factor authentication** in the admin.

**Turn it on**

1. Press **Turn on** and enter your **Current password**.
2. Under **Scan, then confirm**, scan the **QR code for your authenticator app**, or type the **Setup key**.
3. Enter the **Code from your app** to confirm. 2FA stays off until you do.
4. **Save these recovery codes now**: 8 codes, each working once if you lose your phone. They aren't shown again: **Copy** or **Download** them (a text file made in your browser) and keep them somewhere safe.

Turning it on signs out every other session and ends every "remember me" cookie.

**Sign in with it.** After the password, enter the code from the app ("Enter the 6-digit code from your authenticator app."), or press **Use a recovery code**.

**New recovery codes.** **Generate new codes** replaces all of your current codes and needs your password. The page shows how many are left.

**Turn it off** with **Turn off** and your password. Staff who must use 2FA are sent back to set it up.

**Lost phone.** An admin opens the user under **Admin → Users** → **Edit** and presses **Reset 2FA** ([Users](users.md)). Admins can't reset their own.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `REQUIRE_STAFF_2FA` | `true` | People with `admin.access` set up authenticator-app 2FA, or sign in with a passkey, before the admin panel opens. Set `false` only for quick local testing |
| `APP_KEY` | | Encrypts 2FA secrets and recovery codes; changing it makes them unreadable |

## For developers

Staff routes use the `require_staff_two_factor` guard, which sends anyone who still owes 2FA to `/settings/two-factor`. The admin group and every module's admin routes are wrapped like this:

```rust
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};

route
    .prefix("/admin/reviews")
    .middleware((
        Authenticate,
        require_permission(Permission::AdminAccess),
        require_verified_email,
        require_staff_two_factor,
    ))
    .group(|route| { /* … */ });
```

`user.owes_two_factor().await?` answers the same question in a handler; `user.has_two_factor()` says whether it's confirmed.

Tests make a user with 2FA set up, then compute a valid code from their secret ([tests/kernel/two_factor.rs](../../tests/kernel/two_factor.rs)):

```rust
use app::support::two_factor;

let user = create!(User::factory().with_two_factor() { password: PASSWORD }).await?;

let secret = user.two_factor_secret.as_ref().unwrap();
let now = u64::try_from(laravel::now().timestamp().as_second()).unwrap();
let code = two_factor::code_at(secret, now)?;

app.post("/login")
    .form([("email", user.email.as_str()), ("password", PASSWORD)])
    .await
    .assert_redirect_to("/two-factor-challenge");
```

Every 2FA event (turned on or off, reset by an admin, recovery codes made or used, wrong codes) is in the [audit log](audit-log.md).

## Limits and gotchas

- Codes from the current 30-second window, or one either side, are accepted. Each code works once, even inside its window.
- A challenge expires after 5 minutes. 5 wrong codes lock it for a minute; 30 wrong codes in a day block the account's tries for the day and email the owner.
- [Magic links](magic-links.md) and [social sign-in](social-sign-in.md) still ask for the code afterwards. A passkey sign-in doesn't.
- With `REQUIRE_STAFF_2FA` on, staff open the admin with authenticator-app 2FA set up, or when this session signed in with a passkey (`owes_two_factor`; the session remembers it under `auth.passkey_user`). Signing in to a passkey account with only the password still owes the app.
- TOTP only: there is no SMS or email code.

## See also

- [Users and security](../users-and-security.md#two-factor-authentication) and the 2FA rules in [Business rules](../business-rules.md#two-factor-authentication-totp)
- [src/support/two_factor.rs](../../src/support/two_factor.rs), [src/http/handlers/two_factor.rs](../../src/http/handlers/two_factor.rs), [src/http/handlers/two_factor_challenges.rs](../../src/http/handlers/two_factor_challenges.rs), [modules/accounts/src/admin/two_factor_resets.rs](../../modules/accounts/src/admin/two_factor_resets.rs)
