# Revisions

Every save keeps the version it replaces, so a mistake can be undone. Revisions cover pages and every other content type (posts included).

## In the admin

1. Open a page or post in its editor (**Admin → Pages** or **Admin → Posts**, then **Edit**).
2. Find **Revisions** below the form: "Each save keeps the previous version. Restoring saves the current one first."
3. Each entry shows its title, when it was saved and whether it was **Published** or a **Draft** then. Press **Restore** on the one you want.

The page now has that version's title, slug, excerpt and body. The version you replaced becomes a revision of its own, so a restore can be undone the same way.

If your role can't publish and the page is live, restoring doesn't change the page: the old version is sent for approval like any other edit ([Approvals and checks](approvals.md)).

## Settings

None. The newest 50 revisions of each page are kept; the editor lists the newest 20.

## For developers

A revision is a `PageRevision` row: a snapshot of the title, slug, excerpt, body and status, with the id of whoever saved it. The editor's saves take one through `support::editing::update`. Code that writes a page directly and wants the same safety net takes one first:

```rust
use cms_kernel::models::PageRevision;
use laravel::model::update;

PageRevision::snapshot(&page, Some(user.id)).await?; // keeps the newest 50
update!(page { body: &new_body }).await?;
```

Restoring is `PUT /admin/pages/{page}/revisions/{revision}` ([page_revisions.rs](../../src/http/handlers/admin/page_revisions.rs)). It checks `PagePolicy::update`, sends the old version for approval when `PagePolicy::edits_need_approval` says so, and keeps the current slug if another page has taken the old one since.

## Limits and gotchas

- Revisions hold the original language only. Translations, tags, the parent page, the publish time, the search and sharing settings, a type's extra fields and module page fields aren't in them.
- Restoring never publishes or unpublishes: the status stays as it is.
- Media used only by an old revision counts as unused in the media library.
- Revisions of a page go when the page is deleted for good from the [trash](trash.md).

## See also

- PAGE-9 in [Business rules](../business-rules.md#pages-content)
- [src/models/page_revision.rs](../../src/models/page_revision.rs), [src/http/handlers/admin/page_revisions.rs](../../src/http/handlers/admin/page_revisions.rs)
