# Email templates

The `email` module keeps the site's email templates, written in [MJML](https://mjml.io/) and compiled to responsive HTML on the server, and is the one path template email is sent through. Every template uses the site's email style (logo, colours, font, buttons, footer), so changing the style restyles every email. Each save is a version in one language, and old versions can be restored.

Every send checks the site's **suppression list**: addresses that unsubscribed, bounced or marked an email as spam. Bounces come from the mail provider's webhooks, or from a bounce mailbox when email goes out over SMTP. Everything sent is in the **sending log**. Marketing email has to show the site's postal address, and its opens and clicks are counted as the site chooses.

It's part of the [email plan](../plans/email-plugins.md): campaigns in the newsletter module and email from plugins build on it.

## In the admin

**Write a template** (permission `email.templates`, "Edit email templates")

1. Open **Admin → Email**. A new site starts with two templates in the look chosen under Settings: **Message** (`message`, transactional: a heading, text and a button) and **Newsletter** (`newsletter`, marketing: your content, the footer and an unsubscribe link).
2. Press **New template**, or open one. Fill in the **Name**, a **Key** (fixed once saved: features send the template by it, such as `welcome` or `order.shipped`), the **Kind** and the **Subject**. **Preview text** is the line mail apps show after the subject.
3. Write the MJML. The preview beside it is compiled on the server as you type: switch between **Desktop** and **Mobile**, and fill in **Sample values** for the placeholders the template uses. Problems show by line above the preview; warnings point out images without alt text and emails over 102 KB, which Gmail clips.
4. Note **What changed** and press **Save**. MJML that doesn't compile isn't saved.
5. Press **Send a test to me** to get the saved version in your inbox, with the sample values. It's off while there are unsaved changes.

**Translate a template.** Pick another **Language**: the editor opens with a copy of the default language's version. With unsaved changes it asks first, and stays on the current language if you say no. Saving makes that language's first version. Each email goes out in the recipient's language, or the default language when the template has no version in theirs.

**Versions.** The list under the preview shows each save in the language you're editing, with who saved it and their note. **Restore** saves a copy of an older version as the newest one, so nothing is lost.

Creating, saving, restoring and deleting templates are in the audit log.

### Account emails

The emails about accounts (password reset, email confirmation, the two-factor alert and "your email address was changed") are the kernel's. The module only changes how they look, as **Account emails** under Settings → Email chooses:

| Choice | Effect |
| --- | --- |
| **Site style** (default) | The built-in wording, translated as before, in the site's email style: its look, logo, colours, font and footer |
| **Editable** | Templates `core.reset-password`, `core.verify-email`, `core.two-factor-alert` and `core.email-changed` appear under Admin → Email, in the site's look, for staff with `email.templates` to rewrite and translate. Deleting one sets that email back to the site style |
| **Built-in** | The kernel's own plain emails, as without the module |

Whatever the choice, an account email that can't be made (MJML that doesn't compile, a template that lost its link) goes out as the built-in one, and the reason is logged, so a broken template never locks anyone out. Saving refuses a password reset or confirmation template without `{{ url }}`, and an account email can't be made marketing. The templates are given `subject`, `heading`, `intro`, and `url`, `button`, `expiry` and `fallback` (reset and confirmation) or `advice` (the two notices), already translated into the recipient's language. Keys starting with `core.` are kept for these emails.

Account emails don't go through the module's sending path: they're never held back by the suppression list or the module's rate, and they aren't in the sending log. They go through the site's mailer as before, with its backup providers.

### Placeholders

`{{ name }}` in a template is filled in for each email, escaped, from what the sender passes. There's no logic: no conditions, loops or includes, so a template can only show the values it's given. A value can be text or, when a feature passes it as such, HTML it already cleaned (a campaign's Markdown body, for example).

| Placeholder | Filled in with |
| --- | --- |
| `{{ style.site }}`, `{{ style.site_url }}`, `{{ style.logo }}` | The site's name and address, and the logo from the email style |
| `{{ style.background }}`, `{{ style.body }}`, `{{ style.text }}`, `{{ style.link }}`, `{{ style.button }}`, `{{ style.button_text }}` | The colours |
| `{{ style.font }}`, `{{ style.radius }}`, `{{ style.width }}` | The font stack, the button corners (`6px`, `0px` or `999px`) and the content width (`600px`) |
| `{{ style.footer }}`, `{{ style.address }}` | The footer text and the postal address |
| `{{ unsubscribe_url }}`, `{{ unsubscribe_label }}` | In marketing email, the recipient's unsubscribe link and the word "Unsubscribe" in their language |
| Anything else | What the sender passes, such as `{{ heading }}`, `{{ text }}`, `{{ button }}` and `{{ url }}` for the Message template |

The `style.*` values go into the MJML before it's compiled, so sizes and colours work in any attribute. The others are filled into the compiled HTML, so put them in text, links and buttons; saving refuses a template whose placeholders the compiler dropped.

### Suppressions and unsubscribing

**Admin → Email → Suppressions** (permission `email.manage`, "See the sending log, manage the suppression list and bounces") lists the addresses the site doesn't email. They're kept as a SHA-256 hash of the lowercased address, not the address, so to find one, type the whole address and press **Find**: it's hashed before the lookup. **Show all** clears the search. **Add** puts an address on the list for all email or for marketing email; the delete button takes one off. Both are in the audit log, which names the hash.

What an entry stops:

| Entry | Added by | Stops |
| --- | --- | --- |
| All email | A hard bounce, a spam complaint, repeated soft bounces, or staff | Every email to the address, transactional too |
| Marketing email | "All marketing email" on the unsubscribe page, or staff | Marketing email from anything on the site |
| Marketing email from a sender | "Only emails like this one" on the unsubscribe page | Marketing email from that sender (`newsletter`, `plugin:<id>`) |

A send to a suppressed address isn't sent; the sending log shows it as **Suppressed**, with the reason. Transactional email (a receipt, a reply to a message) still reaches someone who only unsubscribed from marketing.

Marketing email always has an unsubscribe link. When the sender passes no `unsubscribe_url` of its own, the module adds one to its own page, `/email/unsubscribe/<token>`. The token holds the site, the address's hash and the sender, signed with `APP_KEY`, so nobody can make one for another address, and links keep working after the log is pruned. Opening the page only asks; a click unsubscribes, so link checkers in mail filters can't. Mail apps' one-click unsubscribe (`List-Unsubscribe-Post`, RFC 8058) posts to the same address. **Unsubscribe links offer** under Settings decides whether the page offers both choices or only "All marketing email"; one-click unsubscribing stops the first one offered.

### Bounces

**Admin → Email → Bounces** sets up how bounces arrive; each webhook address has a copy button, and Admin → Settings → Email delivery links here. Mail providers are chosen once for the whole installation (Admin → Settings → Email delivery), so these settings are too. A bounce or complaint is recorded on the site of the email it's about.

**With a provider** (Resend, Postmark, Mailgun, SendGrid or Brevo), the page shows a webhook for the main provider and one for each backup provider: the address to add in that provider's settings, `/email/webhooks/<provider>`, and the secret that proves a report came from it. Set up every provider that may send, so bounces of email a backup sent are seen too. Two saved providers of the same kind (two Mailgun accounts, say) share one webhook and one secret.

| Provider | Secret | Events to send |
| --- | --- | --- |
| Resend | The webhook's signing secret (`whsec_…`) | `email.bounced`, `email.complained` |
| Postmark | A password you choose: add the webhook with Basic auth, any user name and this password | Bounce, Spam complaint |
| Mailgun | The HTTP webhook signing key (Sending → Webhooks) | Permanent failure, Temporary failure, Spam complaint |
| SendGrid | The verification key of the signed Event Webhook | Bounced, Spam reports |
| Brevo | A token you choose: add the webhook with it as a Bearer token | Hard bounce, Soft bounce, Spam |

Until a provider's secret is saved, its address answers 404; a report that isn't signed with it gets 401. Signed reports older than five minutes are refused, so a captured one can't be replayed. Secrets are stored encrypted and never shown again; leave the field empty to keep the saved one.

**Over SMTP** (the main provider or a backup, or the `.env` mailer), which has no webhooks, set up a **bounce mailbox**: an IMAP mailbox (over TLS, usually port 993) that receives the delivery reports mail servers send back, for example by making it the sender's Return-Path or forwarding bounces to it. Every 10 minutes `email:bounces` reads its unread messages, records the delivery reports (RFC 3464) and spam complaints (RFC 5965) in them, and marks them read. The page shows when it last checked and the last error. Without a mailbox, bounces over SMTP aren't seen.

What a report does:

- A **hard bounce** (the address doesn't exist) or a **spam complaint** suppresses the address for all email at once.
- A **soft bounce** (a full mailbox, a server that's down) is counted. Once an address has as many as **Soft bounces before an address is suppressed** (3 by default) in 30 days, it's suppressed for all email.
- The email it's about, matched by the provider's message id, shows **Bounced**, **Soft bounce** or **Marked as spam** in the sending log.

### The MJML compiler

**Admin → Email → MJML compiler** (staff with `email.manage`; for every site) chooses what turns MJML into HTML:

- **Built-in** (the default): [`mrml`](https://crates.io/crates/mrml), on the server. It covers the components people use; a template with one it doesn't support is refused when it's saved.
- **The MJML API**: the [official service](https://mjml.io/api), which supports every MJML component. Enter the **Application id** and **Secret key** from your account there; saving checks them with the service, and the secret is stored encrypted. The MJML of templates and campaigns is then sent to `api.mjml.io` when it's saved, previewed or first sent. The compiled HTML is cached for 30 days by the source's hash (placeholders are filled in afterwards), so a campaign compiles once, not once per person. If the service doesn't answer (a timeout, a server error), the built-in compiler is used and the reason is logged.

### The sending log

**Admin → Email → Sending log** lists every email sent through a template, newest first: when, the template, the account it went to (if it went to one), what sent it, and its status (**Queued**, **Sent**, **Failed**, **Suppressed**, **Bounced**, **Soft bounce**, **Marked as spam**), with the error for failures. Filter by source, status and dates, or by **Sent to**: type an address to see what was sent to it, matched by its hash like the suppression list. **Clear filters** shows everything again; each template name opens it. Above it, the last 7 days: emails sent, and the share that bounced or was marked as spam. Mail providers start to act at around 5% bounces or 0.3% complaints. The admin overview shows the same week for staff with `email.manage`.

The log names templates and accounts, never addresses. Entries older than **Days to keep the sending log** (90 by default) are deleted by `email:prune`, at the time of the kernel's `cms:prune` (`SCHEDULE_PRUNE`), with the opens and clicks kept per person.

### Opens and clicks

**Open and click tracking** (Settings) decides what's recorded about marketing email; transactional email too with **Track transactional email too**. Test sends are never tracked.

- **Counts only** (the default): an image at `/email/o/<token>` counts opens, and links go through `/email/c/<token>`, which counts the click and goes on. Only how many is kept, per campaign (or sender) and per link, in `email_link_counts`.
- **Per person**: also an entry in `email_events` for each open and click of each email, naming the email's log entry. It's kept as long as the log, is in the person's data export and goes with their account. Mention it in the privacy policy first.
- **Off**: links stay as written and there's no image.

A sender can track less than the site allows, never more (the newsletter's campaigns each choose). The tokens are signed with `APP_KEY` and hold the link, so `/email/c/` only ever goes on to links that were in the email. Opens are an estimate: many mail apps load images for everyone or for no one, so clicks are the figure to trust. Turning tracking down applies to email already sent as well.

### Your data

A person's data export (Settings → Your data) includes, under `email`, what the log keeps about them (by their account or their verified address): date, sender, kind and status of each email, and their opens and clicks if the site tracks per person. It also includes their address's suppressions. Deleting their account deletes their log entries and opens and clicks. Their suppressions stay, because they hold only a hash, and they're what keeps an address that unsubscribed or complained from being emailed again if it comes back. This is the usual reading of keeping a suppression list under the GDPR.

## Settings

Under **Admin → Settings → Email** (permission `settings.manage`), per site:

| Setting | Default | Effect |
| --- | --- | --- |
| **Sender name**, **Sender address**, **Reply-to address** | empty | The From and Reply-To of template email. Empty uses the site's mail settings ([Email delivery](email-delivery.md)) |
| **Account emails** | Site style | Site style, Editable or Built-in ([Account emails](#account-emails)) |
| **Starter look** | Plain | The look of the starter templates: Plain, Newsletter or Announcement. Changing it later doesn't change saved templates |
| **Logo** | empty | An `https://` address or a path on the site, such as `/media/logo.png` |
| **Font** | Sans-serif | Sans-serif, serif, the reader's system font, or monospace |
| **Background colour**, **Content background colour**, **Text colour**, **Link colour**, **Button colour**, **Button text colour** | a neutral palette | Hex colours (`#2563eb`); anything else falls back to the default |
| **Button shape** | Rounded | Rounded, square or pill |
| **Content width in pixels** | 600 | 480 to 760 |
| **Footer text**, **Postal address** | empty | Shown in the starter templates' footers; marketing email shows the postal address, which laws such as CAN-SPAM require |
| **Unsubscribe links offer** | Both | "Only emails like this one" and "All marketing email", or only "All marketing email", on the module's unsubscribe page |
| **Soft bounces before an address is suppressed** | 3 | 1 to 10, counted over 30 days |
| **Days to keep the sending log** | 90 | 7 to 730 |
| **Open and click tracking** | Counts only | Counts only, Per person or Off ([Opens and clicks](#opens-and-clicks)) |
| **Track transactional email too** | off | Tracks transactional email as well as marketing |
| **Add UTM tags to links to the site in new campaigns** | off | The default for a newsletter campaign's UTM tags |
| **Pause a campaign when this many in 100 emails bounce** | 5 | 1 to 50, checked once a campaign has sent 500 emails |
| **Pause a campaign when this many in 10,000 emails are marked as spam** | 30 | 1 to 500; 30 is 0.3%, Gmail's and Yahoo's ceiling for bulk senders |

| `.env` | Default | Effect |
| --- | --- | --- |
| `EMAIL_ENABLED` | `true` | Serve Admin → Email and send template email. `false` turns the module off |
| `EMAIL_PER_MINUTE` | `60` | Template emails sent per minute for each site, shared by everything that sends through the module, so together they stay within the mail provider's limit |

Remove the module with `npm run module:remove email`; its tables (`email_templates`, `email_template_versions`, `email_sends`, `email_suppressions`, `email_bounce_settings`, `email_webhook_secrets`, `email_link_counts`, `email_events`) stay. The newsletter module needs it.

## AI assistant tools

With the mcp module ([AI assistants](../ai-assistants.md)): `email_templates` lists the templates with their languages and placeholders, `email_template_check` compiles MJML as the editor does and reports problems, and `email_template_save` creates a template or saves a new version through the editor's rules. All need `email.templates`. No tool sends email.

## For developers

A module that depends on `cms-module-email` sends a template by its key:

```rust
use cms_module_email::mjml::Values;
use cms_module_email::sending::{self, Outgoing};

sending::send(Outgoing {
    to: user.email.clone(),
    user_id: Some(user.id),
    template: "message".to_owned(),
    locale: user.locale.clone(),
    values: Values::new()
        .text("heading", "Your export is ready")
        .text("button", "Download")
        .text("url", url),
    source: "reviews".to_owned(),
    ..Outgoing::default()
})
.await?;
```

`Outgoing` also takes:

- `reference`: what the email is part of, such as `newsletter:12`; opens and clicks are counted under it. It defaults to `source`.
- `subject`: replaces the template's subject.
- `tracking`: less tracking than the site allows (`Tracking::Off`, `Counts`, `Person`), never more.
- `utm_campaign`: adds UTM tags with this name to links to the site.
- `mjml`: a whole MJML document to send instead of the template's, in the site's style (the newsletter's campaigns written in MJML). The template still decides whether it's marketing or transactional, and the log names it.

`admin::templates::create_marketing(user, name, locale, subject, mjml)` saves MJML as a new marketing template, with a key made from the name (`Spring sale` → `spring-sale`, then `spring-sale-2`). The newsletter keeps campaigns as templates with it.

Marketing email can't go out while the site has no postal address: `send` returns an error saying so (`sending::NO_POSTAL_ADDRESS`). Otherwise `send` first checks the suppression list: a suppressed address gets a `suppressed` row in `email_sends` and no email, and `send` still returns `Ok` with that row, so a sender going through a list carries on. Otherwise it renders the template for the recipient's language with the current site's style, writes a `queued` row and queues a `DeliverEmail` job. The job waits for the site's rate (`email:<site>`, `EMAIL_PER_MINUTE`), sends with an HTML and a plain-text part, and marks the row `sent`, with the provider's message id for matching bounces, or `failed`. The log keeps a SHA-256 of the lowercased address and the user id, never the address. When the provider refuses the address itself (an SMTP `550`, Postmark's inactive recipient), the job doesn't retry: the row is marked `bounced` and the address is suppressed for all email, as a hard bounce would.

Marketing email carries an `unsubscribe_url`: the sender's own (the newsletter has one), or the module's page. It goes in the `List-Unsubscribe` and `List-Unsubscribe-Post` headers for one-click unsubscribing (RFC 8058). `source` decides what "Only emails like this one" stops, so give each sender its own (`newsletter`, `plugin:<id>`).

MJML is compiled by `compiler::compile`, with the installation's compiler: [`mrml`](https://crates.io/crates/mrml), a Rust implementation of MJML 4, without loading `mj-include` files, or the MJML API ([above](#the-mjml-compiler)). `mjml::compile` is always `mrml`. `sending::render_source` is async and goes through `compiler::compile`. The examples module's **Email templates** demo (Admin → Examples) points at each part.

Account emails reach the module through the kernel's mailer, not through `sending::send`. Each of the kernel's account emails (`src/mail.rs`) carries its key and wording in a private header (`cms_kernel::support::core_mail`). The `cms` mailer reads it, asks the switched-on modules through `MailHooks::restyle_mail`, sends the first answer or the built-in email, and removes the header before any provider sees it. So the kernel sends account email the same way with or without this module.

Code that doesn't depend on this module, such as plugins, sends by template key through the kernel's `support::template_mail`: the module answers `MailHooks::mail_templates` (every template but the account emails) and `MailHooks::send_template` for an address, through `sending::send` ([template_mail.rs](../../modules/email/src/template_mail.rs)). See [plugins](plugins.md#sending-email).

Code: [modules/email/src/sending.rs](../../modules/email/src/sending.rs), [account_mail.rs](../../modules/email/src/account_mail.rs), [tracking.rs](../../modules/email/src/tracking.rs), [mjml.rs](../../modules/email/src/mjml.rs), [compiler.rs](../../modules/email/src/compiler.rs), [style.rs](../../modules/email/src/style.rs), [starters.rs](../../modules/email/src/starters.rs), [unsubscribe.rs](../../modules/email/src/unsubscribe.rs), [bounces.rs](../../modules/email/src/bounces.rs) (webhooks), [mailbox.rs](../../modules/email/src/mailbox.rs) (the bounce mailbox), [admin/](../../modules/email/src/admin).

## Limits

- The newsletter's campaigns send through templates. The contact form and comments don't yet; they move over in later steps of the plan, and until then their email isn't checked against the suppression list. Account emails use the templates' look but, on purpose, not the suppression list (see [Account emails](#account-emails)).
- The plain-text part isn't tracked: its links stay as written.
- The bounce mailbox speaks IMAP over TLS only (no STARTTLS on port 143), and finds the bounced address in the report, so a report that doesn't name it (a few old servers) is skipped.
- The preview frame shows images from the site's own address and its media host; images from other hosts appear in the real email but not in the preview.
- The plain-text part is made from the HTML, so check it with a test send if it matters.
