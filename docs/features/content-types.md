# Content types and fields

Pages aren't the only content. **Posts** are a second content type: they live at `/blog/{slug}`, `/blog` lists them newest first, and they have two extra fields, a byline and a "last reviewed" date. Every type shares the page machinery (revisions, scheduling, the trash, translations, tags, SEO, search, feeds, webhooks) and has its own permissions. Types are declared in Rust by the core and modules (the examples module's **Recipes**), or defined per site in **Admin → Content model**.

Modules can also add **page fields**: extra settings on every page and post, such as the comments module's "Comments: on, off or as set for this type".

## In the admin

**Write a post**

1. Open **Admin → Posts** and press **New**.
2. Fill in **Title**, **Slug**, **Excerpt** and **Body** as for a page ([Pages](pages.md)), and the post's own fields: **Byline** (up to 120 characters) and **Last reviewed** (a date).
3. Pick **Status** and, to schedule it, **Publish at**. The publish time is the post's date: `/blog` is ordered by it and the post shows it.
4. Press **Save**. **Translations**, **Revisions**, **Tags** and **Search and sharing** work as for pages.

The list filters by status and searches the title or slug, like **Admin → Pages**.

### Define a content type

1. Open **Admin → Content model** and press **New content type**.
2. Type the **Plural name** (such as *Questions*); the **Key** and **Address** follow it until you change them. Fill in the **Singular name** and pick an **Icon** for the sidebar.
3. Press **Add a field** for each extra field: its **Label**, **Key** and **Kind** (text, long text, Markdown, number, yes or no, date, choice, files from the library, other items, link, colour or a repeating group), its limits, and whether it's **Required**. A **Repeating group** has its own fields; add them under **Fields of each entry**.
4. Press **Save content type**. The type appears in the sidebar with its own list and editor, its items are at `/{address}/{slug}`, and the roles editor lists its five permissions under **Content types**.

The key can't change once the type exists, and the address can't change while it has items. To remove a type, delete its items, including those in the trash; the bin then appears next to it.

### Globals

A global is one set of fields for the whole site, such as **Company details** with a phone number and opening hours. Define it in **Admin → Content model** with **New global**: a **Name**, a **Key** and fields, as for a type. Then fill it in under **Admin → Globals**; with more than one language, each language's tab has its own text fields, and those left empty show the original's. Every page of the site can show it: a template reads `page.props.globals.company?.phone`, and Markdown fields arrive as sanitized HTML.

### Module page fields

Installed modules that add page fields get a section each in the page and post forms, under the module's name. For example, with the [comments](comments.md) module, **Comments** chooses **As set for this content type**, **On** or **Off** for that page alone. Values are checked when you save.

## Settings

| Permission | Allows |
| --- | --- |
| `posts.view` | See posts in the admin, including drafts, and the **Posts** sidebar entry |
| `posts.create`, `posts.edit` | Write posts and edit them |
| `posts.publish` | Publish, schedule and unpublish posts |
| `posts.delete` | Move posts to the trash, restore them and delete them for good |

| `content_model.manage` | Define, change and remove content types and globals in **Admin → Content model** |
| `globals.edit` | Fill in the site's globals in **Admin → Globals** |
| `content.{key}.view` … `.delete` | The same five for a type defined in the admin, such as `content.faq.publish` |

Page permissions grant nothing on posts, and the reverse. The built-in `editor` role has all five for posts; give roles a defined type's permissions in **Admin → Roles**.

## For developers

**Reading a type's items.** Items of every type are rows in `pages` with a `content_type` column, so the usual page queries work. Filter by type when you want one:

```rust
use cms_kernel::models::Page;
use cms_kernel::support::content_types::{self, POST};

let posts = Page::live()
    .filter(Page::content_type.eq(POST.key))
    .order_by(Page::published_at.desc())
    .limit(10)
    .get()
    .await?;

let kind = content_types::of(&posts[0]); // &POST
```

**Adding a type** takes a few steps, all in the kernel today:

1. Declare it in [src/support/content_types.rs](../../src/support/content_types.rs) and add it to `ALL`:

   ```rust
   pub const EVENT: ContentType = ContentType {
       key: "event",
       singular: "Event",
       plural: "Events",
       prefix: "events", // items live at /events/{slug}
       permissions: [
           Permission::EventsView,
           Permission::EventsCreate,
           Permission::EventsEdit,
           Permission::EventsPublish,
           Permission::EventsDelete,
       ],
       fields: &[
           Field { key: "starts_on", label: "Starts on", kind: FieldKind::Date, required: true },
           Field { key: "venue", label: "Venue", kind: FieldKind::Text { max: 120 }, required: false },
       ],
   };

   pub const ALL: [&ContentType; 3] = [&PAGE, &POST, &EVENT];
   ```

2. Add the five `Permission` variants in [src/models/role.rs](../../src/models/role.rs): the enum, `CORE`, `key()` (`"events.view"`…) and `label()`. The roles editor lists them from there.
3. Add a site handler like [posts.rs](../../src/http/handlers/posts.rs) (a list, and `pages::serve` / `page_translations::serve` with your type for one item) and its three routes in `site()` in [src/routes/web.rs](../../src/routes/web.rs): `/events`, `/events/{*path}` and `/{locale}/events/{*path}`. Add a Vue list page like `resources/js/site/pages/posts/Index.vue`; items render with `pages/Show`, which shows the type's fields.
4. Add a sidebar entry next to **Posts** in [AdminLayout.vue](../../resources/js/admin/layouts/AdminLayout.vue), pointing at `/admin/content/event`. The admin's list and form at `/admin/content/{type}` are generic and need no new code.
5. Add Japanese for the labels, then run `npm run types:generate`, `npm run routes:generate` and `npm run translations:check`.

The sitemap, search, feeds, menus, webhooks, the Checks panel and redirects all go through `ALL` and `Page::url_in`, so the new type appears in them at its own address.

**Field kinds** are a closed enum (`FieldKind`): text, long text, Markdown, number, toggle, date, choice, media, reference, link, colour and group; [the design](../content-types.md#field-kinds) lists their rules. The server checks every value against its type's fields and refuses keys the type doesn't declare.

**Types defined in the admin** are rows in `content_models`, built into `ContentType`s by [src/support/content_model.rs](../../src/support/content_model.rs). `content_types::find`, `of` and `all` include the current site's, so code that goes through them needs nothing new.

**Page fields from a module** use the same `Setting` declarations as module settings:

```rust
const PAGE_FIELDS: &[Setting] = &[
    Setting::toggle("featured", "Feature on the examples page"),
    Setting::text("subtitle", "Subtitle").help("A line shown under the title on the examples page."),
    Setting::choice("tone", "Tone", &[("calm", "Calm"), ("bold", "Bold")]),
];

// In the module's `impl Module`:
fn page_fields(&self) -> &'static [Setting] {
    PAGE_FIELDS
}

// Reading them, in a handler or a hook:
let fields = cms_kernel::modules::page_fields::of(page.id, "examples").await?;
let featured = fields.toggle("featured");
```

The site's page component gets them as the `fields` prop, `{ module: { key: value } }`, with defaults for anything never saved.

## Limits and gotchas

- Slugs are unique across every type: a post and a page can't both use `about`.
- [Approvals](approvals.md) are for pages only. Someone who can't publish posts may save drafts, but their edits to a live post are refused.
- An item asked for under another type's address (`/pages/my-post`) redirects (`301`) to its own.
- A defined type's address can't be one of the site's own paths (`admin`, `blog`, `search`…), a language code or another type's.
- Changing a defined type's fields keeps what items already have; values that no longer fit aren't shown until they're edited.

## See also

- [Content types: the design](../content-types.md), [Modules: page fields](../modules.md#page-fields), the TYPE rules in [Business rules](../business-rules.md#content-types)
- [src/support/content_types.rs](../../src/support/content_types.rs), [src/http/handlers/admin/entries.rs](../../src/http/handlers/admin/entries.rs), [src/modules/page_fields.rs](../../src/modules/page_fields.rs)
