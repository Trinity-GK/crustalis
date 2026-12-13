# Pages

Pages are the site's main content: a title, a slug, an optional excerpt, a Markdown body and a status. A published page lives at `/pages/{path}`, where the path spells out its parent pages (`/pages/about/team`).

## In the admin

**Write a page**

1. Open **Admin → Pages** and press **New page**.
2. Fill in **Title**. The **Slug** (lowercase letters, numbers and dashes) follows it until you change it: accented letters are spelled out, and a title in Japanese gets `page-` and random letters, so type a slug of your own for those ([Addresses](addresses.md#slugs)). **Excerpt** is optional; it is used as the description when there is no meta description.
3. Write the **Body** in the visual editor, or as Markdown under **Markdown**. **Preview** shows it exactly as the site will. See [Markdown and blocks](markdown-and-blocks.md).
4. Pick a **Parent page**, or leave **None (top level)**.
5. Set **Status** to **Draft** or **Published** and press **Save**.

If your role can't publish, the form says "Your role can save drafts; an editor publishes them." Your changes to a live page then wait for approval ([Approvals and checks](approvals.md)).

**Schedule a page.** Set **Status** to **Published** and pick a later **Publish at** time. The page stays hidden until then ("Scheduled: the page stays hidden until then.") and goes live by itself. Leave **Publish at** empty to publish now.

**Tag a page.** Type up to 10 names under **Tags**. Each tag gets a page at `/tags/{slug}` listing its live pages, and, with the [feeds](feeds.md) module, a feed. `Rust` and `rust` are one tag.

**Find a page.** The list filters by status (**All statuses**, **Draft**, **Published**, **Scheduled**, **Awaiting approval**) and searches the title or slug, the last edited first. Pages with changes waiting are marked **Awaiting approval**.

**The trash.** Deleting moves a page to **Trash**, which posts and other content types share: each item says what it was and where it lived. **Restore** puts it back; after 30 days it's deleted for good. Ctrl+K (⌘K on a Mac) opens the command palette, which also finds pages by title or slug.

**Duplicate a page.** Press **Duplicate** in the list or the editor. The copy is a draft with the same text, parent, tags and translations, a slug like `about-copy`, and opens in the editor. In the editor, save your changes first: it copies the saved page.

**Rename or move a page.** Change the slug or the parent and save. Everything below it moves too, and the old address answers with a `301` to the new one ([SEO and sitemaps](seo.md#old-addresses)).

Other sections of the page form: **Revisions** ([Revisions](revisions.md)), **Translations** ([Translations](translations.md)), **Search and sharing** ([SEO and sitemaps](seo.md)), the **Checks** panel ([Approvals and checks](approvals.md)), and one section per module that adds page fields ([Content types and fields](content-types.md#module-page-fields)).

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `SCHEDULE_PUBLISH` | `* * * * *` | When `pages:publish-scheduled` refreshes the site's caches after a scheduled page goes live (cron, UTC, or `off`) |
| `APP_LOCALES` | `en,ja` | Each language besides `APP_LOCALE` gets a translation tab |

Permissions: `pages.view`, `pages.create`, `pages.edit`, `pages.publish`, `pages.delete` ([Roles and permissions](roles-and-permissions.md)).

## For developers

Every page query starts from the current site. `Page::live()` returns what visitors may see: published, not trashed, and due.

```rust
use cms_module_pages::models::Page;

let newest = Page::live()
    .order_by(Page::published_at.desc())
    .limit(5)
    .get()
    .await?;

for page in &newest {
    let url = page.url_in("en", page.address()); // "/pages/about/team"
}
```

`Page::on_site()` is the starting point for anything else (drafts, the trash). Never use `Page::query()` or `db::table("pages")` for content: a test fails if code outside the models does ([multi-site](multi-site.md)).

To save content the way the editor does, with its permission checks, approvals, audit entries and cache refresh, use the module's `support::editing::{create, update, trash}` ([editing.rs](../../modules/pages/src/support/editing.rs)); another module reaches it as `cms_module_pages::support::editing` and requires `pages`. The admin's handlers and the AI assistant tools both go through it.

Scheduled pages need no job of their own: `Page::live()` hides them until their time. The scheduler only refreshes cached lists and emits `PageWentLive` ([Events and listeners](events-and-listeners.md)):

```sh
cargo run -- pages:publish-scheduled   # the pages module's command
cargo run -- schedule:list
```

In tests, the factory makes pages in any state:

```rust
let draft = Page::factory().create().await?;
let live = Page::factory().published().create().await?;
let post = Page::factory().published().post().create().await?;
let binned = Page::factory().trashed().create().await?;
```

## Limits and gotchas

- Slugs are unique across the whole site and every content type: a post and a page can't both be `about`.
- A page can be nested 8 levels deep, and can't sit under itself or a page below it.
- Tags, the parent page and the publish time change only with a direct save. Changes sent for approval carry the text only.
- Drafts and scheduled pages are a `404` for visitors, exactly like a page that doesn't exist. Staff with `pages.view` see drafts at their public address.
- Visitors only ever get the rendered, sanitized HTML, never the Markdown or the author.

## See also

- [Content](../content.md#pages) and the PAGE, TAG and SEO rules in [Business rules](../business-rules.md#pages-content)
- [modules/pages/src/models/page.rs](../../modules/pages/src/models/page.rs), [modules/pages/src/admin/pages.rs](../../modules/pages/src/admin/pages.rs), [modules/pages/src/support/page_paths.rs](../../modules/pages/src/support/page_paths.rs), [modules/pages/src/listeners.rs](../../modules/pages/src/listeners.rs), [modules/pages/src/support/tags.rs](../../modules/pages/src/support/tags.rs)
