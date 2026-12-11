# Email templates

The `email` module keeps the site's email templates, written in [MJML](https://mjml.io/) and compiled to responsive HTML on the server, and is the one path template email is sent through. Every template uses the site's email style (logo, colours, font, buttons, footer), so changing the style restyles every email. Each save is a version in one language, and old versions can be restored.

It's the first part of the [email plan](https://github.com/Trinity-GK/crustalis/pull/6): campaigns in the newsletter module, suppressions and bounces, and email from plugins build on it.

## In the admin

**Write a template** (permission `email.templates`, "Edit email templates")

1. Open **Admin → Email**. A new site starts with two templates in the look chosen under Settings: **Message** (`message`, transactional: a heading, text and a button) and **Newsletter** (`newsletter`, marketing: your content, the footer and an unsubscribe link).
2. Press **New template**, or open one. Fill in the **Name**, a **Key** (fixed once saved: features send the template by it, such as `welcome` or `order.shipped`), the **Kind** and the **Subject**. **Preview text** is the line mail apps show after the subject.
3. Write the MJML. The preview beside it is compiled on the server as you type: switch between **Desktop** and **Mobile**, and fill in **Sample values** for the placeholders the template uses. Problems show by line above the preview; warnings point out images without alt text and emails over 102 KB, which Gmail clips.
4. Note **What changed** and press **Save**. MJML that doesn't compile isn't saved.
5. Press **Send a test to me** to get the saved version in your inbox, with the sample values.

**Translate a template.** Pick another **Language**: the editor opens with a copy of the default language's version. Saving makes that language's first version. Each email goes out in the recipient's language, or the default language when the template has no version in theirs.

**Versions.** The list under the preview shows each save in the language you're editing, with who saved it and their note. **Restore** saves a copy of an older version as the newest one, so nothing is lost.

Creating, saving, restoring and deleting templates are in the audit log.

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

## Settings

Under **Admin → Settings → Email** (permission `settings.manage`), per site:

| Setting | Default | Effect |
| --- | --- | --- |
| **Sender name**, **Sender address**, **Reply-to address** | empty | The From and Reply-To of template email. Empty uses the site's mail settings ([Email delivery](email-delivery.md)) |
| **Starter look** | Plain | The look of the starter templates: Plain, Newsletter or Announcement. Changing it later doesn't change saved templates |
| **Logo** | empty | An `https://` address or a path on the site, such as `/media/logo.png` |
| **Font** | Sans-serif | Sans-serif, serif, the reader's system font, or monospace |
| **Background colour**, **Content background colour**, **Text colour**, **Link colour**, **Button colour**, **Button text colour** | a neutral palette | Hex colours (`#2563eb`); anything else falls back to the default |
| **Button shape** | Rounded | Rounded, square or pill |
| **Content width in pixels** | 600 | 480 to 760 |
| **Footer text**, **Postal address** | empty | Shown in the starter templates' footers; marketing email shows the postal address, which laws such as CAN-SPAM require |

| `.env` | Default | Effect |
| --- | --- | --- |
| `EMAIL_ENABLED` | `true` | Serve Admin → Email and send template email. `false` turns the module off |
| `EMAIL_PER_MINUTE` | `60` | Template emails sent per minute for each site, shared by everything that sends through the module, so together they stay within the mail provider's limit |

Remove the module with `npm run module:remove email`; its tables (`email_templates`, `email_template_versions`, `email_sends`) stay.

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
})
.await?;
```

`send` renders the template for the recipient's language with the current site's style, writes a row to `email_sends` and queues a `DeliverEmail` job. The job waits for the site's rate (`email:<site>`, `EMAIL_PER_MINUTE`), sends with an HTML and a plain-text part, and marks the row `sent` or `failed`. The log keeps a SHA-256 of the lowercased address and the user id, never the address. A marketing template needs an `unsubscribe_url` value; its email carries it in `List-Unsubscribe` and `List-Unsubscribe-Post` headers for one-click unsubscribing (RFC 8058).

MJML is compiled by [`mrml`](https://crates.io/crates/mrml), a Rust implementation of MJML 4, without loading `mj-include` files. It covers the components people use; one it doesn't support is refused with an error saying so. The examples module's **Email templates** demo (Admin → Examples) points at each part.

Code: [modules/email/src/sending.rs](../../modules/email/src/sending.rs), [mjml.rs](../../modules/email/src/mjml.rs), [style.rs](../../modules/email/src/style.rs), [starters.rs](../../modules/email/src/starters.rs), [admin/](../../modules/email/src/admin).

## Limits

- The newsletter, contact form, comments and core mail don't send through templates yet; they move over in later steps of the plan, as do suppressions, bounces and the sending log screen.
- The preview frame shows images from the site's own address and its media host; images from other hosts appear in the real email but not in the preview.
- The plain-text part is made from the HTML, so check it with a test send if it matters.
