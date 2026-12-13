# Revisions

Every save keeps the version it replaces, so a mistake can be undone. Revisions cover pages and every other content type (posts included).

## In the admin

1. Open a page or post in its editor (**Admin → Pages** or **Admin → Posts**, then **Edit**).
2. Find **Revisions** below the form: "Each save keeps the previous version. Restoring saves the current one first."
3. Each entry shows its title, when it was saved and whether it was **Published** or a **Draft** then. Press **Restore** on the one you want.

The page now has that version's title, slug, excerpt, body, the type's own fields and the module page fields. The version you replaced becomes a revision of its own, so a restore can be undone the same way.

Translations keep revisions of their own. With a language tab open, **Revisions** lists that translation's versions, and **Restore** brings back its title, slug, excerpt, body and translated fields.

If your role can't publish and the page is live, restoring doesn't change the page: the old version is sent for approval like any other edit ([Approvals and checks](approvals.md)).

## Settings

None. The newest 50 revisions of each page, and of each of its translations, are kept; the editor lists the newest 20.

## For developers

A revision is a `PageRevision` row: a snapshot of the title, slug, excerpt, body, status, the type's own fields (`fields`) and the module page fields (`module_fields`), with the id of whoever saved it. `locale` is empty for the original page; a translation's revisions carry its language and come from `PageRevision::snapshot_translation`. Revisions from before fields were kept have `fields` empty (`None`), and restoring them leaves the fields as they are. The editor's saves take one through `support::editing::update`. Code that writes a page directly and wants the same safety net takes one first:

```rust
use cms_module_pages::models::PageRevision;
use laravel::model::update;

PageRevision::snapshot(&page, Some(user.id)).await?; // keeps the newest 50
update!(page { body: &new_body }).await?;
```

Restoring is `PUT /admin/pages/{page}/revisions/{revision}` ([page_revisions.rs](../../modules/pages/src/admin/page_revisions.rs)), for the original and for translations alike. It checks `PagePolicy::update`, sends the old version for approval when `PagePolicy::edits_need_approval` says so, and keeps the current slug if another page has taken the old one since.

## Limits and gotchas

- Tags, the parent page, the publish time and the search and sharing settings aren't in revisions. Restoring leaves them as they are.
- Restoring never publishes or unpublishes: the status stays as it is.
- Media used only by an old revision counts as unused in the media library.
- Revisions of a page go when the page is deleted for good from the [trash](trash.md).

## See also

- PAGE-9 in [Business rules](../business-rules.md#pages-content)
- [modules/pages/src/models/page_revision.rs](../../modules/pages/src/models/page_revision.rs), [modules/pages/src/admin/page_revisions.rs](../../modules/pages/src/admin/page_revisions.rs)
