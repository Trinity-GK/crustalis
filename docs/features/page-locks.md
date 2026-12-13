# Page locks

Two people editing the same page would overwrite each other. Opening a page's or post's editor takes a **soft lock** on it: anyone else who opens it sees who is editing and a read-only form until they choose to take over. A save is also refused if the page changed since the form was loaded, so nobody silently overwrites someone else's work.

## In the admin

**Someone else is editing.** Open a page another person has open. A notice says "Ada is editing this page." and the form is read-only. You can read it, or press **Take over** to edit it yourself.

**Someone took over from you.** Your editor shows "Ada took over editing this page." "Your form keeps your text so you can copy it, but it can no longer be saved." Copy what you need, then press **Take back** if you should continue.

**Others with the page open.** With live updates running, the editor also shows "Also editing: Ada, Ben", and when one of them saves, "Ada saved this page." with **Load latest version** (or "Ada sent changes to this page for approval."). See [Live updates](live-updates.md).

**A save that would overwrite.** If the page was saved after you loaded the form, your save is refused: "Someone else saved this page after you opened it. Copy your changes, load the latest version and save again."

The lock lets go by itself: when you leave the editor or close the tab, or 90 seconds after the last renewal. The open editor renews it every 30 seconds while you're active, and stops after 5 minutes without a key press or click.

## Settings

None. The times are fixed in code: the lock lapses after 90 seconds (`LOCK_TTL_SECONDS`), the editor renews every 30 seconds, and stops renewing after 5 idle minutes.

Without a WebSocket server (`BROADCAST_CONNECTION=log`), locks still work: a taken-over editor turns read-only at its next renewal, within 30 seconds, instead of at once. The overwrite check doesn't need WebSockets at all.

## For developers

The editor talks to two JSON endpoints ([page_locks.rs](../../modules/pages/src/admin/page_locks.rs)):

| Request | Does |
| --- | --- |
| `POST /admin/pages/{page}/lock` with `{"take_over": false}` | Claims or renews the lock; answers a `LockClaim` (`held`, and the `holder` when someone else has it) |
| `POST /admin/pages/{page}/lock` with `{"take_over": true}` | Takes it over and broadcasts `PageLockTaken` on the page's presence channel |
| `DELETE /admin/pages/{page}/lock` | Lets go |

All three need `PagePolicy::update` on the page. The save itself carries the `updated_at` the form loaded with; `PageLock::check_save(&page, &user, version)` refuses it when the page changed since, or when someone else holds the lock.

The take-over event is an ordinary broadcast event, sent at once rather than through the queue:

```rust
#[derive(Event)]
#[event(broadcast(presence = "pages.{page_id}", immediately))]
pub struct PageLockTaken {
    pub page_id: u64,
    pub from: u64,
    pub by: String,
}
```

The admin's [EditLock.vue](../../modules/pages/resources/js/admin/components/EditLock.vue) listens for it with `usePresence` and turns the form read-only for the user named in `from`.

## Limits and gotchas

- Every save through `support::editing::update` runs `check_save`, so an AI assistant's save is refused too while someone else holds the lock. The `updated_at` check only applies when the caller sends the version it loaded.
- Only people who may edit the page can claim, renew or take over its lock, or join its presence channel.
- Translations share their page's lock, and a translation's save is refused if it changed since its form was loaded. Two people adding the *first* translation in a language at the same moment are not caught: the second save replaces the first.

## See also

- LOCK-1 to LOCK-5 in [Business rules](../business-rules.md#editing-locks), [Realtime](../realtime.md)
- [modules/pages/src/models/page_lock.rs](../../modules/pages/src/models/page_lock.rs), [modules/pages/src/admin/page_locks.rs](../../modules/pages/src/admin/page_locks.rs), [modules/pages/resources/js/admin/components/EditorPresence.vue](../../modules/pages/resources/js/admin/components/EditorPresence.vue)
