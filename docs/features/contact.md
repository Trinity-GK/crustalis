# Contact form

The `contact` module adds a ready-made contact form at `/contact` and an inbox for its messages under **Admin → Messages**. Each message is also emailed to the site's contact address. The [forms](forms.md) module keeps its submissions in the same inbox, so it requires this module.

## In the admin

**Send messages somewhere.** Open **Admin → Settings**, fill in **Contact email** and press **Save settings**. Each new message is emailed there, with the sender as the reply-to address. Without one, messages only wait in the inbox.

**Put the form on the site.** Link `/contact` from a menu: **Admin → Menus**, **Add item**, a **Link** of `/contact` ([Menus](menus.md)).

**Read messages.** Open **Admin → Messages** (needs **Read contact form messages**, `contact.read`). Unread messages are marked, with a **:count unread** count; filter with **Unread**. Opening a message marks it read. **Reply by email** opens your mail app; **Back to messages** returns to the list. Submissions from the forms module show **Form: :name** and each answer under its label. Delete a message from its page.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `CONTACT_ENABLED` | `true` | Serve `/contact` and Admin → Messages |
| **Contact email** (Admin → Settings) | empty | Where each message is emailed |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` | unset | With both set, the form also needs a Cloudflare Turnstile check |
| `MAIL_MAILER`, `MAIL_FROM_ADDRESS` | | How the email is sent |

Remove it with `npm run module:remove contact`, after removing [forms](forms.md), which requires it. Its `contact_messages` table stays.

## For developers

Plugins hear `contact.received` ([plugin events](plugins.md#events)); events that name a person need the plugin's `people` capability and give it a token instead of the address.

The form posts `name`, `email` and `message` (10–5,000 characters), plus the honeypot's `website` and `form_token` fields. It supports live validation (Precognition), and after a successful send it redirects back to the page the form was on, so a module can show the same form elsewhere.

A test from the module, with mail faked:

```rust
let mail = mail::fake();

app.post("/contact")
    .header("referer", "/contact")
    .json(json!({
        "name": "Ada",
        "email": "ada@example.com",
        "message": "Hello, I'd like a quote.",
        "website": "",
        "form_token": form_token(),
    }))
    .await
    .assert_redirect_to("/contact");

let saved = ContactMessage::query().first().await?.expect("the message was kept");
mail.assert_queued_where::<ContactMessageEmail>(|queued| queued.subject() == "New message from Ada");
```

`form_token()` is an encrypted timestamp from ten seconds ago ([modules/contact/tests/mod.rs](../../modules/contact/tests/mod.rs)). The same honeypot is available to other public forms as `cms_kernel::support::honeypot` (`issue()` for the page, `passes(website, form_token)` on submit), with `support::turnstile` beside it.

AI assistants get `contact_messages_list` (needs `contact.read`), which lists messages and form submissions, optionally only `unread` ones or one `form`. Listing doesn't mark them read.

The module implements `personal_data` and `forget`: a person's data export includes the messages sent from their confirmed address, and deleting their account deletes them.

## Limits and gotchas

- Five messages a minute per visitor. Submissions with the hidden field filled in, or sent within two seconds of the form appearing, are refused and nothing is kept.
- Messages belong to an account only once its email address is confirmed, since anyone can type someone else's address.
- Only roles with `contact.read` (and admins) can read and delete messages. The permission was `messages.read` before contact became a module; roles kept their grants.

## See also

- [Content → Contact form](../content.md#contact-form) and CONTACT rules in [Business rules](../business-rules.md#contact-form)
- [modules/contact/src/lib.rs](../../modules/contact/src/lib.rs), [modules/contact/src/site.rs](../../modules/contact/src/site.rs), [modules/contact/src/admin.rs](../../modules/contact/src/admin.rs), [modules/contact/src/tools.rs](../../modules/contact/src/tools.rs)
