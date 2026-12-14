# Users

Everyone who signs in has one account, shared by the site and the admin. Visitors sign up on the site; staff are customers whose role grants `admin.access`. Admins manage accounts under **Admin → Users**, and can view the site as a customer to help with support. Those screens, signing up, resetting a forgotten password and the person's own profile, password, sessions and data pages are the [accounts module](../modules/accounts.md)'s (in the `blog` and `site` presets). Without it people still sign in, set up two-factor and confirm their address, and `user:create-admin` makes admins; nobody can sign up or reset a password, and the layouts leave those links out (`accountPages` in the shared props).

## In the admin

**Create the first admin** on the command line, never through a web form:

```sh
cargo run -- user:create-admin
cargo run -- user:create-admin --name="Ada" --email=ada@example.com   # still asks for the password
```

The password needs 12+ characters with upper and lower case letters and a number. Without a terminal, it's read from stdin, never from an option.

**Add a user**

1. Open **Admin → Users** and press **New user**.
2. Fill in **Name**, **Email**, **Role**, **Password** and **Confirm password**, then **Create user**.

**Change a user.** Press **Edit** on their row. You can change the name, email and role, **Set a new password (optional)**, and turn **Suspended** on. A suspended user can't sign in and is signed out on their next request. Changing the role, password or suspension asks for your password first ([Sudo mode](sudo-mode.md)). Setting a new password signs them out everywhere.

**Reset two-factor authentication**, for example after a lost phone: **Edit** → **Two-factor authentication** → **Reset 2FA**. They can sign in with just their password until they set it up again.

**Delete a user.** Use the delete action on their row and confirm. Their pages stay without an author. See [Your data](your-data.md) for what goes with the account.

**Find a user.** The list searches name or email and filters by role and status (**Active**, **Suspended**). A **2FA** badge marks who has two-factor turned on; the name opens the account.

**Sign in as a customer**

1. Open the customer under **Admin → Users** → **Edit**.
2. Press **Sign in as this user** and confirm your password.
3. The site opens in a new session with a banner: "You are viewing the site as … (opened by …)". Press **Stop** to end it.

The session ends by itself after `IMPERSONATION_MINUTES`. Account settings (password, email, 2FA, sessions, API tokens) are blocked while impersonating.

**Visitors sign up** at `/register` (**Create an account**) unless `REGISTRATION_ENABLED=false`. They then confirm their address from an email ("Confirm your email address") before the dashboard, API tokens or the admin open. **Send a new link** sends another; **Wrong address? Change it** opens the profile. Changing the address in **Settings → Profile** asks for confirmation again, and the old address is told.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `REGISTRATION_ENABLED` | `true` | Public sign-up at `/register`; off, it's a `404` and admins still create users |
| `REQUIRE_EMAIL_VERIFICATION` | `true` | New and changed addresses are confirmed by a signed link (60 minutes) |
| `PASSWORD_BREACH_CHECK` | `true` | Refuse new passwords found in Have I Been Pwned |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` | unset | With both set, sign-up and the contact form also need a Cloudflare Turnstile check |
| `IMPERSONATION_MINUTES` | `60` | How long an admin may view the site as a customer |
| `REQUIRE_STAFF_2FA` | `true` | Staff set up 2FA before the admin opens ([Two-factor authentication](two-factor.md)) |

Permissions: `users.manage` for **Admin → Users**, `users.impersonate` to sign in as a customer.

## For developers

New passwords go through the `NotBreached` rule next to the framework's `password` rule ([modules/accounts/src/breached_passwords.rs](../../modules/accounts/src/breached_passwords.rs), in the accounts module):

```rust
use cms_module_accounts::breached_passwords::NotBreached;

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed, NotBreached)]
    password: Password,
}
```

Public forms are kept free of bots with a honeypot (a hidden `website` field and an encrypted timestamp) and, when configured, Turnstile. The contact module does it like this ([modules/contact/src/site.rs](../../modules/contact/src/site.rs)):

```rust
use cms_kernel::support::{honeypot, turnstile};

// The form page sends both to the browser:
props! { "honeypot" => honeypot::issue()?, "turnstile" => turnstile::site_key() }

// The handler checks them:
if !honeypot::passes(input.website.as_deref(), input.form_token.as_deref()) {
    invalid!(form_token => "We couldn't send your message. Please reload the page and try again.");
}
if !turnstile::passes(input.captcha.as_deref()).await {
    invalid!(captcha => "Please complete the check that you're not a robot.");
}
```

A module that keeps data by email address matches it with `user.verified_email()`, which is `None` until the address is confirmed.

In tests, the user factory makes each kind of account:

```rust
let customer = User::factory().create().await?;
let editor = User::factory().editor().with_two_factor().create().await?;
let admin = User::factory().admin().with_two_factor().create().await?;
let unconfirmed = User::factory().unverified().create().await?;
let suspended = User::factory().suspended().create().await?;
let writer = User::factory().role("writer").create().await?;
```

## Limits and gotchas

- Emails are stored lower-case and belong to one account.
- An admin can't remove their own admin role, suspend or delete themselves, so one admin always remains.
- Staff (anyone with `admin.access`), suspended users and yourself can't be impersonated. The hand-over token works once, for 60 seconds.
- An impersonation ends as soon as the admin who started it is suspended, deleted or loses the permission.
- If Have I Been Pwned doesn't answer within 3 seconds, the password is accepted. Turnstile is the opposite: no answer from Cloudflare refuses the form.
- Turnstile covers sign-up and the contact form; other public forms use the honeypot and rate limits only.

## See also

- [Users and security](../users-and-security.md#accounts) and the AUTH, BOT, IMP and ADMIN rules in [Business rules](../business-rules.md#accounts-and-authentication)
- [Configuration](../configuration.md#application)
- [modules/accounts/src/admin/users.rs](../../modules/accounts/src/admin/users.rs), [modules/accounts/src/impersonations.rs](../../modules/accounts/src/impersonations.rs), [src/support/impersonation.rs](../../src/support/impersonation.rs), [modules/accounts/src/registrations.rs](../../modules/accounts/src/registrations.rs), [modules/accounts/src/password_resets.rs](../../modules/accounts/src/password_resets.rs), [src/console/create_admin.rs](../../src/console/create_admin.rs)
