# Events and listeners

The core announces what happens (a sign-in, a password change, a page saved, a scheduled page going live) as events. Code reacts to them with listeners, so a module can do its own work when content changes without touching the core. The audit log, the page cache refresh, slug redirects, webhooks and API token revocation are all listeners.

## Settings

None. Events and listeners are code. A broadcast event (see below) needs the realtime settings in [Live updates](live-updates.md) to reach browsers.

## For developers

**The events you can listen to** ([src/events/mod.rs](../../src/events/mod.rs)):

| Event | When |
| --- | --- |
| `Registered`, `Login`, `Logout`, `Failed`, `Lockout` | Accounts and sign-in (`Login` carries the method: password, 2FA, email link, linked account, passkey) |
| `EmailVerified { user_id }` | A user confirmed their email address with the link they were sent |
| `PasswordChanged { user_id }` | A password changed in any way: by the user, a reset link or an admin |
| `SignedOutElsewhere { user_id }` | Whatever the user signed in to besides this browser should stop working: the password changed, they signed out their other devices, or they turned on two-factor. The API and AI assistant modules revoke their tokens |
| `PasswordUpdated`, `PasswordReset`, `PasswordResetLinkSent`, `PasswordConfirmed` | The individual password actions, for the audit log |
| `OtherDeviceLogout`, `SessionRevoked` | Signing out other devices |
| `TwoFactorEnabled`, `TwoFactorDisabled`, `RecoveryCodesGenerated`, `RecoveryCodeUsed`, `TwoFactorChallengeFailed` | Two-factor authentication |
| `ContentChanged {}` | Pages, translations or waiting changes were written. Broadcast to staff screens, no data |
| `PageSaved { page_id, by, proposed }` | Someone saved, or proposed a change to, a page. Broadcast to its editors |
| `PageLockTaken { page_id, from, by }` | Someone took over a page's editor ([Page locks](page-locks.md)) |
| `PageWentLive { page }` | A scheduled page or entry's time came. Sent once per page by `pages:publish-scheduled`. The pages module's (`cms_module_pages::events`) |
| `Announced { site_id, name, data, people }` | Something happened that [plugins](plugins.md#events) may hear, such as `contact.received`. Code sends it with `events::announce`; the plugins module turns it into calls to the plugins that listen for `name` |

Model events come from the framework for every model: `Created<Page>`, `Updated<Page>`, `Deleted<Page>`, and the same for `PageTranslation`, `PageChange` and the rest. Editing or publishing by hand fires `Updated<Page>`; only scheduled pages fire `PageWentLive`.

**A listener in a module.** An `async fn` with `#[listener]`, taking `Event<T>`. The framework finds it in the module crate like the core's own; declare the file as a module in `lib.rs` (`pub mod listeners;`). This one is the webhooks module's ([modules/webhooks/src/listeners.rs](../../modules/webhooks/src/listeners.rs)):

```rust
use laravel::event::{Event, listener};
use laravel::model::{Created, Updated};

use cms_module_pages::events::PageWentLive;
use cms_module_pages::models::Page;

#[listener]
pub async fn webhook_page_created(event: Event<Created<Page>>) {
    delivery::page_changed("page.created", &event.model).await;
}

#[listener]
pub async fn webhook_page_updated(event: Event<Updated<Page>>) {
    delivery::page_changed("page.updated", &event.model).await;
}

#[listener]
pub async fn webhook_page_went_live(event: Event<PageWentLive>) {
    delivery::page_changed("page.went_live", &event.page).await;
}
```

A listener returns nothing, so report errors yourself. The api module revokes tokens when a password changes ([modules/api/src/lib.rs](../../modules/api/src/lib.rs)):

```rust
use cms_kernel::events::PasswordChanged;

#[listener]
pub async fn revoke_tokens_on_password_change(event: Event<PasswordChanged>) {
    if let Err(error) = PersonalAccessToken::revoke_all(event.user_id).await {
        laravel::report(error);
    }
}
```

`Updated<T>` tells you what changed: `event.changes.has(Page::slug)` and `event.changes.old(Page::slug)`.

**Inside the write's transaction.** `#[listener(at_dispatch)]` runs while the model is being written and may return an error, which rolls the write back. The pages module keeps page paths and old-slug redirects this way ([listeners.rs](../../modules/pages/src/listeners.rs)):

```rust
#[listener(at_dispatch)]
pub async fn path_on_page_updated(event: Event<Updated<Page>>) -> laravel::Result<()> {
    if event.changes.has(Page::slug) || event.changes.has(Page::parent_id) {
        page_paths::rebuild().await?;
    }

    Ok(())
}
```

Use it only for data that must change together with the write. Anything slow or external (HTTP, email) belongs in a plain listener, or a queued job it dispatches.

**Firing an event.** Use the `emit!` macro: it dispatches and, if a listener fails, reports the error instead of failing the request.

```rust
cms_kernel::emit!(cms_kernel::events::ContentChanged {});
```

A module defines its own events with `#[derive(Event)]`, in its own crate. To push one to browsers, add `#[event(broadcast(...))]`; the comments module's `CommentPublished` is public, per page:

```rust
#[derive(Event)]
#[event(broadcast(public = "comments.{page_id}", immediately))]
pub struct CommentPublished {
    pub page_id: u64,
    pub comment: CommentView,
}
```

**Testing a listener.** Do what triggers the event through HTTP and assert the effect. The api module's test changes a password and checks the tokens are gone ([modules/api/tests/mod.rs](../../modules/api/tests/mod.rs)):

```rust
#[laravel::test]
async fn api_2_changing_a_password_revokes_api_tokens(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;
    token_for(&user).await?;

    app.put("/settings/password")
        .acting_as(&user)
        .form([
            ("current_password", PASSWORD),
            ("password", "Another-Horse-43"),
            ("password_confirmation", "Another-Horse-43"),
        ])
        .await
        .assert_redirect();
    assert_eq!(tokens_of(&user).await?, 0);

    Ok(())
}
```

Use `broadcast::fake()` to assert broadcasts and `queue::fake()` to assert jobs a listener queued ([Writing tests](writing-tests.md)).

## Limits and gotchas

- A module's listeners stay registered while the module is switched off with its `*_ENABLED` setting. Check for yourself, as the webhooks module does (`if !crate::enabled() { return; }`).
- Model events fire for every site's rows. Console commands run on the default site unless they choose one, but the scheduled tasks that work on content loop over every site: the pages module's `pages:prune` and `pages:publish-scheduled` enter each site in turn, so `PageWentLive` fires with the page's own site current ([Multi-site](multi-site.md)).
- `PageWentLive` is only sent by the scheduler. Without a running scheduler (`schedule:work`), scheduled pages still go live for visitors, but listeners never hear of it.
- Broadcasts that update an open screen should be `immediately`; queued ones wait for the worker's next poll.
- The account and content events are part of the stable module API; the others may change in a minor release ([The module API](../module-api.md#stable)).

## See also

- [Notifications](../notifications.md): to tell people about something, send a notice (`cms_kernel::notices::send`) rather than emailing from a listener; each person then chooses where they get it.
- [Live updates](live-updates.md), [Webhooks](webhooks.md), [Audit log](audit-log.md), [Realtime](../realtime.md), [The module API](../module-api.md)
- [src/events/mod.rs](../../src/events/mod.rs), [src/listeners/mod.rs](../../src/listeners/mod.rs), [modules/pages/src/listeners.rs](../../modules/pages/src/listeners.rs), [modules/webhooks/src/listeners.rs](../../modules/webhooks/src/listeners.rs)
