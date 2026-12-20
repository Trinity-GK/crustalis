# Social sign-in

People can sign in, or sign up, with a Google, GitHub or Microsoft account. A returning person is found by the provider's ID for them, and a new account or a link to an existing one needs an email address the provider has confirmed. It's the **social_login** module, installed by default and in the `blog` and `site` presets.

## In the admin

Nothing to set up in the admin. Once a provider is configured, the sign-in pages of both services, and the site's sign-up page, show **Continue with Google** (or GitHub, Microsoft) next to the email form.

1. Press **Continue with …** and sign in at the provider.
2. Someone new gets an account, already confirmed, if registration is on.
3. Someone whose account has the same confirmed address is linked to it and signed in.
4. If the account has authenticator-app 2FA, the code is asked next.

Cancelling at the provider goes back to the sign-in page.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `SOCIAL_PROVIDERS` | empty | Comma-separated: `google`, `github`, `microsoft`. Others answer `404` |
| `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET` | | Google's OAuth app |
| `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET` | | GitHub's OAuth app |
| `MICROSOFT_CLIENT_ID`, `MICROSOFT_CLIENT_SECRET` | | Microsoft's OAuth app |
| `REGISTRATION_ENABLED` | `true` | Off, no new account is made through a provider |

At each provider, register the callback `{APP_URL}/auth/{provider}/callback`, for example `https://example.com/auth/github/callback`. The site and the admin have different `APP_URL`s, so register both callbacks if staff sign in this way too.

```ini
SOCIAL_PROVIDERS=google,github
GOOGLE_CLIENT_ID=…
GOOGLE_CLIENT_SECRET=…
GITHUB_CLIENT_ID=…
GITHUB_CLIENT_SECRET=…
```

## For developers

The routes are `GET /auth/{provider}/redirect` and `GET /auth/{provider}/callback` ([modules/social_login/src/logins.rs](../../modules/social_login/src/logins.rs)). The pages get the configured providers as `modules.social_login.providers`, and the module's `LoginOption.vue` shows the buttons. Linked accounts are `SocialAccount` rows (`cms_module_social_login::SocialAccount`). They're in the person's data export under `modules.social_login`, and go when the owner of an unconfirmed address takes the account back (`AccountHooks::reclaim`).

Tests fake the provider with the framework's `social::fake()` ([modules/social_login/tests](../../modules/social_login/tests/mod.rs)):

```rust
use laravel::auth::social::{self, Provider};

fn with_google() -> Application {
    app::testing::configure().with_env("SOCIAL_PROVIDERS", "google").create()
}

#[laravel::test(app = with_google)]
async fn new_people_sign_up_with_a_verified_address(app: Application) -> laravel::Result<()> {
    let social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-1").name("Ada Lovelace").verified_email("Ada@Example.com"),
    );

    app.get("/auth/google/redirect").await.assert_redirect();
    social.assert_redirected(Provider::GOOGLE);
    app.get("/auth/google/callback").await.assert_redirect_to("/dashboard");

    Ok(())
}
```

## Limits and gotchas

- An address the provider hasn't confirmed never links or signs up.
- Linking to an account whose own address was never confirmed takes it back for the address's owner: its password, remember token, 2FA, passkeys, linked accounts, sessions and API tokens go, then the address is marked confirmed. This stops someone who signed up with another person's address from keeping a way in.
- New accounts get a random password. They can set one with **Forgot password?**.
- Suspended accounts can't sign in this way either.
- Only these three providers are built in.

## See also

- [Users and security](../users-and-security.md#accounts) and the SOCIAL rules in [Business rules](../business-rules.md#accounts-and-authentication)
- [Configuration](../configuration.md#application)
