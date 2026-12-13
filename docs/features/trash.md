# Trash

Deleting a page or post doesn't remove it. It goes to the trash, disappears from the site at once, and can be restored for 30 days. After that the scheduler deletes it for good.

## In the admin

**Move something to the trash**

1. In **Admin → Pages** (or **Admin → Posts**), press the delete button on its row.
2. Confirm "Move “About” to the trash?": "It goes offline right away. You can restore it from the trash for 30 days."

**Restore it, or delete it for good**

1. In **Admin → Pages**, press **Trash (3)** (the number is how many items are in it). It lists trashed pages and posts, newest first, with when each was **Deleted**.
2. Press **Restore** to bring an item back as it was: same status, slug, translations and tags. If it was published, it's live again.
3. Or press the delete button and confirm "Delete “About” for good?". This can't be undone.

"Pages here are deleted for good after 30 days." Restoring and deleting for good are recorded in the [audit log](audit-log.md).

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `SCHEDULE_PRUNE` | `0 3 * * *` | When `pages:prune` deletes items trashed more than 30 days ago (with the kernel's `cms:prune`, which prunes the audit log). Cron, UTC, or `off` |

Listing the trash needs `pages.view`. Restoring or deleting an item for good needs the delete permission of its type (`pages.delete`, `posts.delete`).

## For developers

Trashing sets `deleted_at`; nothing else changes. A trashed item is a `404` everywhere on the site, and `Page::live()` leaves it out. Use the pages module's `support::editing::trash` to trash an item the way the admin does, with its permission check, audit entry and cache refresh:

```rust
use cms_module_pages::support::editing;

editing::trash(&user, &mut page).await?;
```

Empty the trash by hand, or check what the schedule will run:

```sh
cargo run -- pages:prune
cargo run -- schedule:list
```

`pages:prune` deletes pages and posts trashed more than 30 days ago (`TRASH_DAYS` in [trashed_pages.rs](../../modules/pages/src/admin/trashed_pages.rs)). Deleting a page for good also deletes its revisions and translations.

## Limits and gotchas

- The 30 days are fixed in code, not a setting.
- With [several sites](multi-site.md), `pages:prune` empties every site's trash. Each site's trash screen lists only its own pages.
- A trashed page keeps its slug, so no other page can take it until the trashed one is deleted for good.
- Links to a trashed page show up as errors in the [Checks panel](approvals.md) (`link-missing`), and preview links to it stop working.
- Media isn't trashed: deleting a file in the [media library](media-library.md) removes it at once.

## See also

- PAGE-8 in [Business rules](../business-rules.md#pages-content), [Content](../content.md#pages)
- [modules/pages/src/admin/trashed_pages.rs](../../modules/pages/src/admin/trashed_pages.rs), [modules/pages/resources/js/admin/pages/admin/pages/Trash.vue](../../modules/pages/resources/js/admin/pages/admin/pages/Trash.vue), [modules/pages/src/console.rs](../../modules/pages/src/console.rs)
