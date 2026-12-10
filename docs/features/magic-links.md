# Magic links

A magic link signs someone in from an email instead of their password. It's the **magic_links** module, installed by default and in the `blog` and `site` presets. It works once, for 15 minutes, and only when they press a button on the page it opens, so a mail scanner that opens links can't use it up.

## In the admin

Both sign-in pages (site and admin) have **Email me a sign-in link instead**.

1. On the sign-in page, press **Email me a sign-in link instead**.
2. Enter your **Email** and press **Email me a link**.
3. Open the link in the email. The page says "Press the button to finish signing in. The link works once." Press **Log in** (on the admin, **Sign in**).
4. If you have two-factor authentication, enter your code as usual.

The answer is the same whether or not the address has an account: "If that email has an account, we've sent it a sign-in link."

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `MAGIC_LINKS_ENABLED` | `true` | Offer the link. Off (or without the module: `npm run module:remove magic_links`), the login pages don't offer it and `/login/link` answers `404` |
| `MAIL_MAILER`, `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME` | | The link is sent by email; it needs a working mailer in production |

## For developers

The link is a `MagicLinkEmail` ([modules/magic_links/src/mail.rs](../../modules/magic_links/src/mail.rs)) queued to the user. The login pages show the option through the module's `LoginOption.vue` ([Modules](../modules.md)). The routes are `GET`/`POST /login/link` (ask for one; 3 a minute) and `GET`/`POST /login/link/{token}` (open it, then use it).

Tests fake the mailer and read the link out of the queued email ([modules/magic_links/tests](../../modules/magic_links/tests/mod.rs)):

```rust
use app::modules::magic_links::mail::MagicLinkEmail;
use app::support::honeypot;

let mail = laravel::mail::fake();
let token = honeypot::issue()?.token;
app.travel(3.seconds()); // past the honeypot's minimum fill time

app.post("/login/link")
    .form([("email", user.email.as_str()), ("form_token", token.as_str())])
    .await
    .assert_redirect();

let url = mail.queued::<MagicLinkEmail>().first().unwrap().mailable().url.clone();
let link = &url[url.find("/login/link/").unwrap()..];

app.get(link).await.assert_ok().assert_guest();          // opening it changes nothing
app.post(link).await.assert_redirect_to("/dashboard");  // pressing the button signs in
```

Each sign-in is recorded in the [audit log](audit-log.md) as "Signed in with an email link".

## Limits and gotchas

- Unknown and suspended addresses get the same answer as real ones, and no email.
- Authenticator-app 2FA still applies after the link.
- Using a link on an account whose address was never confirmed takes the account back for the address's owner: the password, passkeys, 2FA, linked accounts and sessions someone else set up are removed, and the address counts as confirmed.
- The request form has the same honeypot as sign-up; a request that fails it gets the normal answer and no email.

## See also

- [Users and security](../users-and-security.md#accounts) and the LINK rules in [Business rules](../business-rules.md#accounts-and-authentication)
- [modules/magic_links/src/links.rs](../../modules/magic_links/src/links.rs), [modules/magic_links/src/logins.rs](../../modules/magic_links/src/logins.rs)
