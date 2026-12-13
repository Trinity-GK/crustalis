# Forms

The `forms` module lets staff build forms without code: a quote request, an event sign-up, a feedback form. Each form lives at `/forms/<slug>`, goes on a page with a `form` block, and its submissions land in the same inbox as contact messages.

The module requires the [contact](contact.md) module, which holds the inbox.

## In the admin

**Build a form**

1. Open **Admin → Forms** and press **New form**.
2. Fill in **Name**; the **Slug** follows it until you change it. The form lives at `/forms/<slug>`.
3. Under **Fields**, press **Add field** for each question. Give it a **Label**, a **Kind** (**Text**, **Email**, **Long text**, **Number**, **Choice** or **Checkbox**), tick **Required** if needed, and add optional **Help**. A **Choice** takes its **Options**, one per line. **Move up**, **Move down** and **Remove field** rearrange them.
4. Write the **Success message** visitors see after sending.
5. Under **Notify**, list the email addresses each submission is sent to, separated by commas.
6. Press **Save**.

Each field's key comes from its label when the form is saved (`Your name` becomes `your_name`).

**Put it on a page.** Add a `form` block to the page body (below). It shows a button that opens the form.

**Read submissions.** They arrive in **Admin → Messages**, marked with the form's name and the sender's address, with each answer under its label. The inbox button beside a form in **Admin → Forms** shows that form's submissions only, and the eye opens the form on the site. Reading them needs `contact.read`; building forms needs `forms.manage` ("Manage forms" in **Admin → Roles**).

Creating, saving and deleting a form is recorded in the audit log.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `FORMS_ENABLED` | `true` | Serve `/forms/<slug>` and **Admin → Forms**. `false` turns the module off without removing it |
| `TURNSTILE_SITE_KEY`, `TURNSTILE_SECRET_KEY` | unset | With both set, submissions also need a Cloudflare Turnstile check |

Permission: `forms.manage`. Remove the module with `npm run module:remove forms`; its submissions stay in the inbox.

## For developers

Plugins hear `form.submitted` ([plugin events](plugins.md#events)); events that name a person need the plugin's `people` capability and give it a token instead of the address.

The block, in a page body:

````markdown
```form
form: quote-request
text: Tell us about your project.
button: Request a quote
```
````

`form` is the slug; a missing or malformed slug renders nothing. `button` defaults to "Open the form". The block is a plain link to the form, so it works without JavaScript ([src/lib.rs](../../modules/forms/src/lib.rs)).

A visitor's answers are posted to `/forms/<slug>/submissions` as `values` keyed by field key, with the honeypot fields the page provides. A test, from [tests/mod.rs](../../modules/forms/tests/mod.rs):

```rust
use app::modules::contact::mail::ContactMessageEmail;
use app::modules::contact::models::ContactMessage;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_quote_request_reaches_the_inbox(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let form = quote(&app).await?; // created through POST /admin/forms

    app.post("/forms/quote/submissions")
        .json(json!({
            "values": { "your_name": "Ada", "email": "ada@example.com", "budget": "Large" },
            "website": "",
            "form_token": form_token(),
        }))
        .await
        .assert_redirect();

    let message = ContactMessage::query().first().await?.expect("the submission was kept");
    assert_eq!(message.form.as_deref(), Some("Quote request"));
    for address in form.notify_addresses() {
        mail.assert_queued_where::<ContactMessageEmail>(|queued| queued.has_to(&address));
    }
    Ok(())
}
```

**AI assistant tools** ([mcp](mcp.md)): `forms_list` (needs `forms.manage`) and `forms_submissions` (needs `contact.read`). Both only read.

## Limits and gotchas

- A form has 1 to 30 fields; a choice has 1 to 30 options of up to 120 characters; up to 10 notification addresses.
- Answers are checked on the server: required fields, valid email addresses and numbers, choices from the list, up to 255 characters of text and 5,000 of long text.
- Bots are kept out by a honeypot field, a minimum fill time and a limit of five submissions a minute per visitor.
- Changing a field's label changes its key, so older submissions keep the labels they were sent with.
- `forms.manage` alone doesn't show the submissions: those are in **Admin → Messages**, behind `contact.read`.

## See also

- [Content → Forms](../content.md#forms), [Contact form](contact.md), [Markdown and blocks](markdown-and-blocks.md)
- [modules/forms/src/admin.rs](../../modules/forms/src/admin.rs), [modules/forms/src/site.rs](../../modules/forms/src/site.rs), [modules/forms/src/tools.rs](../../modules/forms/src/tools.rs)
