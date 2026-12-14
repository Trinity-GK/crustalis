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

## Backup providers

Once a provider is saved, **Add a backup** adds up to three more, each with its own settings: another API provider, or an SMTP server. The tabs above the form switch between **Main provider**, **Backup 1** and so on.

When the main provider can't send an email (a sending limit, an outage, a rejected key, a server that doesn't answer), the first backup sends it at once, in the same attempt, then the next backup if that one fails too. A provider that failed is passed over for five minutes and then tried first again. Nothing waits for a retry.

A provider that refuses the recipient itself (an SMTP `550` for a mailbox that doesn't exist, Postmark's inactive recipient) isn't a reason to switch: no other provider can deliver to that address either. The [email module](email.md) then puts the address on its suppression list.

Each tab's **Send test email** goes through that provider alone, so you know a backup works before it's needed. Removing the main provider makes the first backup the main one. Each backup must allow sending from its own **From address**: verify the domain with every provider you add.

## Sender domain

Under each provider's form, **Sender domain** shows whether the domain of its **From address** (or the server's sender, `MAIL_FROM_ADDRESS`) has the DNS records mail servers check:

| Record | Looked up at | Why |
| --- | --- | --- |
| SPF | The domain itself (`v=spf1 …`) | Lists the servers that may send for the domain. Resend, Postmark and SendGrid check it on their own return-path subdomain instead, so a missing one there isn't always a problem |
| DKIM | The provider's usual selectors: `resend._domainkey` for Resend, `s1` and `s2` for SendGrid, `brevo1`, `brevo2` and `mail` for Brevo, Mailgun's and common SMTP ones | Signs each email. Postmark's selectors change with each key, so the check can't tell |
| DMARC | `_dmarc.<domain>` (`v=DMARC1 …`) | Gmail and Yahoo require it of bulk senders. `v=DMARC1; p=none;` is a safe start |

Each shows **Found** (with the record), **Missing** or **Couldn't tell**. The page looks them up when it opens a provider and on **Check again**. Lookups go to Cloudflare's DNS over HTTPS (`cloudflare-dns.com`), with only the domain's name; the server needs nothing but outgoing HTTPS. Newly added records can take a while to show, as DNS caches expire.

## Settings

Permission: **Change site settings** (`settings.manage`), plus a recent password confirmation for saving, removing and test emails. Changes are recorded in the [audit log](audit-log.md). The providers serve the whole installation, every site included.

## For developers

The app's default mailer is `cms` ([src/support/mail_providers.rs](../../src/support/mail_providers.rs)), set up in [src/app.rs](../../src/app.rs). While providers are saved, it sends through the main one's API (or SMTP, with `lettre`) and goes down the backups on any error but a refused recipient (`mail_providers::recipient_refused`, an error holding `RecipientRefused`). Otherwise it hands each email to `.env`'s mailer, kept under the name `env`. `mail::mailer("env")` still sends through `.env`'s mailer on purpose.

The key or password is stored in `mail_settings.secret`, encrypted with `APP_KEY`, and never sent to the browser: the page only knows that one is saved. Each process reads the settings at most every 30 seconds, so queue workers pick up a change within half a minute.

Tests fake the provider with `client::fake()` (from [modules/admin/tests/mail_settings.rs](../../modules/admin/tests/mail_settings.rs)):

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
- Which providers failed lately is kept in each process: a queue worker and the admin each find out for themselves, after one failed attempt.
- Each provider reports bounces through its own webhook, set up under Admin → Email → Bounces with the email module. A backup whose webhook isn't set up there doesn't report the bounces of the email it sent.

## See also

- [Configuration → Mail](../configuration.md#mail) for the `.env` settings
- [modules/admin/src/mail_settings.rs](../../modules/admin/src/mail_settings.rs), [modules/admin/resources/js/admin/pages/admin/EmailSettings.vue](../../modules/admin/resources/js/admin/pages/admin/EmailSettings.vue)
