# Email delivery

Admin → Settings → Email delivery picks the service every email goes through: password resets, notifications, newsletters, form replies. Choose a provider, paste its API key (or an SMTP server's details), and send a test email to yourself. No `.env` change or redeploy is needed.

Until a provider is saved, email goes out as `.env` says (`MAIL_MAILER`), as before. The page says which mailer that is, and warns when it's `log`, which only writes emails to the log.

## Providers

| Provider | What it needs |
| --- | --- |
| Resend | An API key with sending access |
| Postmark | The server's API token |
| Mailgun | A sending API key, the sending domain (such as `mg.example.com`) and its region (US or EU) |
| SendGrid | An API key with Mail Send access |
| Brevo | An API key |
| SMTP server | Host, port (587, 465, 2525 or 25), encryption (STARTTLS or TLS from the start), user name and password |

Every provider only sends from addresses on a domain you've verified with it. The **From address** and **From name** here replace `MAIL_FROM_ADDRESS` and `MAIL_FROM_NAME` for emails that don't choose their own sender; leave them empty to keep `.env`'s.

**Use the server's settings** removes the provider, and email goes back to `.env`'s mailer.

## Settings

Permission: **Change site settings** (`settings.manage`), plus a recent password confirmation for saving, removing and test emails. Changes are recorded in the [audit log](audit-log.md). One provider serves the whole installation, every site included.

## For developers

The app's default mailer is `cms` ([src/support/mail_providers.rs](../../src/support/mail_providers.rs)), set up in [src/app.rs](../../src/app.rs). While a provider is saved, it sends through that provider's API (or SMTP, with `lettre`). Otherwise it hands each email to `.env`'s mailer, kept under the name `env`. `mail::mailer("env")` still sends through `.env`'s mailer on purpose.

The key or password is stored in `mail_settings.secret`, encrypted with `APP_KEY`, and never sent to the browser: the page only knows that one is saved. Each process reads the settings at most every 30 seconds, so queue workers pick up a change within half a minute.

Tests fake the provider with `client::fake()` (from [tests/mail_settings.rs](../../tests/mail_settings.rs)):

```rust
let http = client::fake().with("api.postmarkapp.com/*", json!({ "MessageID": "pm-1" }));
// … save a Postmark provider …
laravel::mail::to("reader@example.com").send(Hello).await?;

http.assert_sent(|request| request.url() == "https://api.postmarkapp.com/email");
```

## Limits and gotchas

- SMTP servers must be on the public internet, and on one of the usual ports. A server on this machine or a private network (a local relay, Mailpit) is only allowed while `APP_ENV=local`. Elsewhere, set it up in `.env` instead.
- Amazon SES isn't on the list: it needs the `ses` feature and AWS credentials, so it stays a `.env` setting (`MAIL_MAILER=ses`).
- Provider-specific options in code, such as Resend templates and topics, only work with the `.env` mailer.
- A failed test email shows the provider's error, so you can fix the key or domain right away.

## See also

- [Configuration → Mail](../configuration.md#mail) for the `.env` settings
- [src/http/handlers/admin/mail_settings.rs](../../src/http/handlers/admin/mail_settings.rs), [resources/js/admin/pages/admin/EmailSettings.vue](../../resources/js/admin/pages/admin/EmailSettings.vue)
