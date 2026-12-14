# Your data

Anyone signed in can download what the CMS keeps about them, as JSON, and delete their own account. An admin can delete an account for them, for example after an erasure request; it does the same. Each installed module adds what it keeps and deletes it with the account.

## In the admin

The page is **Settings → Your data** on the site (`/settings/account`), and **My account → Your data** in the admin.

**Download your data**

1. Press **Download (JSON)**.
2. Confirm your password if asked ([Sudo mode](sudo-mode.md)). The file downloads.

It holds your account (name, email, role, language, whether 2FA is on), sessions, passkey names, linked accounts, audit entries by or about you, media you uploaded, and under `modules` what each module keeps: pages you wrote (`modules.pages.pages_written`), API token names, contact messages from your address, comments, a newsletter subscription. Password hashes, 2FA secrets, token hashes and passkey keys are never in it.

**Delete your account**

1. Press **Delete account…**.
2. **Enter your password to confirm** and press **Delete my account**.

You're signed out everywhere, and the account goes with its passkeys, linked accounts, API tokens and what modules keep. Pages you wrote stay, without an author, and audit entries stay without naming you.

**Delete someone else's account** under **Admin → Users** with the delete action on their row ([Users](users.md)).

## Settings

None. The page is always there for signed-in people.

## For developers

A module that stores anything about people implements both hooks. `personal_data` returns what goes into the export under the module's name (`None` when there is nothing); `forget` deletes it in the same transaction as the account. The contact module ([modules/contact/src/lib.rs](../../modules/contact/src/lib.rs)):

```rust
use cms_kernel::modules::{Module, SectionFuture, Task};

impl Module for Contact {
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let messages = sent_by(user).await?;
            if messages.is_empty() {
                return Ok(None);
            }
            Ok(Some(json!(messages
                .iter()
                .map(|message| json!({ "name": message.name, "message": message.message, "created_at": message.created_at }))
                .collect::<Vec<_>>())))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            if let Some(email) = user.verified_email() {
                ContactMessage::query()
                    .filter(ContactMessage::email.eq(email))
                    .delete()
                    .await?;
            }
            Ok(())
        })
    }
}
```

Match data kept by email with `user.verified_email()`, never `user.email`: until the address is confirmed it returns `None`, since anyone can sign up with someone else's address. Leave secrets out of the export. Both hooks are asked of every installed module, switched on or off.

Test both through the real routes:

```rust
let response = app
    .get("/settings/account/export")
    .acting_as(&user)
    .with_session(app::testing::sudo())
    .await;
let data: serde_json::Value = serde_json::from_str(&response.text())?;
assert_eq!(data["modules"]["contact"][0]["message"], "Hello there");

app.delete("/settings/account")
    .acting_as(&user)
    .form([("password", "Correct-Horse-42")])
    .await
    .assert_redirect_to("/");
```

## Limits and gotchas

- The only admin can't delete their own account. Make someone else an admin first.
- If any module's `forget` fails, nothing is deleted: the account and every module's data stay as they were.
- Data kept by an unconfirmed address is neither exported nor deleted with that account.
- Not available while an admin is viewing the site as you.
- Pages and media stay. Delete or reassign them separately if a request covers them.

## See also

- [Users and security](../users-and-security.md#accounts) and the GDPR rules in [Business rules](../business-rules.md#accounts-and-authentication)
- [Modules: the Rust half](../modules.md#the-rust-half)
- [modules/accounts/src/settings/account_exports.rs](../../modules/accounts/src/settings/account_exports.rs), [modules/accounts/src/settings/account.rs](../../modules/accounts/src/settings/account.rs), [modules/accounts/tests/data.rs](../../modules/accounts/tests/data.rs) (the accounts module; modules still add their data through `personal_data` and `forget` in the kernel)
