# Passkeys

A passkey signs you in with your fingerprint, face or device PIN instead of a password: Face ID, Touch ID, Windows Hello, an Android phone or a security key. The server keeps only the public key, and the browser offers it only on this site's own domain, so a passkey can't be phished.

## In the admin

The page is **Settings → Passkeys** on the site, and **My account → Passkeys** in the admin. The two are separate: a passkey made on one isn't offered on the other.

**Add a passkey**

1. Open **Passkeys**. You confirm your password first ([Sudo mode](sudo-mode.md)).
2. Give it a **Name** (for example "Work laptop") and press **Add a passkey**.
3. Follow your browser's prompt.

Each passkey shows when it was added and last used. **Rename** opens a small form; **Remove** asks first. Both change only your own.

**Sign in with it.** On the sign-in page press **Sign in with a passkey** and use your device. No password and no authenticator-app code are asked: the device check is two factors already.

If the page says "Passkeys aren't available on this address", the service runs on an IP address (see below). "This browser doesn't support passkeys" means the browser has no WebAuthn support.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `APP_URL` | | Its host is the passkey domain (the relying party). It must be a name: use `http://localhost:8000` locally, not `http://127.0.0.1:8000` |

There is no switch to turn passkeys off; with an IP address in `APP_URL` they're hidden and their endpoints answer `404`.

## For developers

The ceremonies live in [src/support/passkeys.rs](../../src/support/passkeys.rs): `start_registration` / `finish_registration` and `start_sign_in` / `finish_sign_in`, each keeping its challenge in the session for 5 minutes. `passkeys::available()` says whether this service can offer them.

The routes are `POST /login/passkey/options` and `POST /login/passkey` for signing in, and `/settings/passkeys` (behind `require_password`) for managing them.

Tests run as `localhost`, since browsers only accept passkeys for a domain name ([tests/passkeys.rs](../../tests/passkeys.rs)):

```rust
fn app_on_localhost() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "http://localhost")
        .create()
}

#[laravel::test(app = app_on_localhost)]
async fn registration_options_name_this_site(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/settings/passkeys/options")
        .acting_as(&user)
        .with_session(app::testing::sudo())
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("rp.id", "localhost")
        .assert_json_path("authenticatorSelection.userVerification", "required");

    Ok(())
}
```

## Limits and gotchas

- At most 10 passkeys per account.
- The relying party comes from `APP_URL`, never from the request's `Host` header, which a phishing proxy could set.
- Site and admin have different `APP_URL`s, so they are different relying parties.
- With `REQUIRE_STAFF_2FA` on, a passkey counts as staff's second factor when it's how they signed in: they open the admin without an authenticator app. Signing in to the same account with only the password still asks for one ([Two-factor authentication](two-factor.md)). AI assistants' tokens keep working for staff who have a passkey, since they're issued from a signed-in session.
- Linking a social account or using a magic link on an account whose address was never confirmed removes its passkeys, along with the password ([Social sign-in](social-sign-in.md)).

## See also

- [Users and security](../users-and-security.md#passkeys) and the PASSKEY rules in [Business rules](../business-rules.md#accounts-and-authentication)
- [src/http/handlers/passkeys.rs](../../src/http/handlers/passkeys.rs), [src/http/handlers/passkey_logins.rs](../../src/http/handlers/passkey_logins.rs), [src/http/handlers/passkey_registrations.rs](../../src/http/handlers/passkey_registrations.rs)
