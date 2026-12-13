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

The key can't change once the type exists, and the address can't change while it has items. To remove a type, delete its items, including those in the trash; until then its bin is greyed out and says how many are left.

### Globals

A global is one set of fields for the whole site, such as **Company details** with a phone number and opening hours. Define it in **Admin → Content model** with **New global**: a **Name**, a **Key** and fields, as for a type. Then fill it in under **Admin → Globals**; with more than one language, each language's tab has its own text fields, and those left empty show the original's. Every page of the site can show it: a template reads `page.props.modules.pages.globals.company?.phone`, and Markdown fields arrive as sanitized HTML.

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
use cms_module_pages::models::Page;
use cms_module_pages::support::content_types::{self, POST};

let posts = Page::live()
    .filter(Page::content_type.eq(POST.key))
    .order_by(Page::published_at.desc())
    .limit(10)
    .get()
    .await?;

let kind = content_types::of(&posts[0]); // &POST
```

**Adding a type in code** is a module's job. A site's editors can also define one without code in **Admin → Content model** ([above](#define-a-content-type)).

1. Declare it in the module as a `ContentType` constant, with `ContentType::new` and its fields built with `Field::new`. The examples module's recipes ([modules/examples/src/lib.rs](../../modules/examples/src/lib.rs)):

   ```rust
   use cms_kernel::models::Permission;
   use cms_module_pages::support::content_types::{ContentType, Field, FieldKind};

   pub const RECIPE: ContentType = ContentType::new(
       "recipe",
       "Recipe",
       "Recipes",
       "recipes",           // items live at /recipes/{slug}
       "i-lucide-chef-hat", // the admin sidebar's icon
       [
           Permission::Module("examples.recipes_view"),
           Permission::Module("examples.recipes_create"),
           Permission::Module("examples.recipes_edit"),
           Permission::Module("examples.recipes_publish"),
           Permission::Module("examples.recipes_delete"),
       ],
   )
   .fields(&[
       Field::new("serves", "Serves", FieldKind::Text { max: 40 }),
       Field::new("minutes", "Minutes", FieldKind::Number { min: 1, max: 1440 }),
       Field::new("tips", "Tips", FieldKind::Markdown { max: 5000 }),
       // `.required()` makes a field required.
   ]);
   ```

2. Return it from `PageHooks::content_types` (the module registers its [page hooks](../modules.md#page-hooks) in `extend`), and list its five permissions with labels in `Module::permissions` so the roles editor offers them:

   ```rust
   fn content_types(&self) -> &'static [ContentType] {
       &[RECIPE]
   }
   ```

3. Add Japanese for the labels in the module's `lang/ja/*.json`, then run `npm run types:generate` and `npm run translations:check`.

With the module switched on, the kernel does the rest. It serves `/recipes`, `/recipes/{slug}` and `/{locale}/recipes/{slug}` ([content_lists.rs](../../modules/pages/src/site/content_lists.rs)), and adds a sidebar entry with the type's icon for people who hold its view permission. The admin's list and form at `/admin/content/{type}` are generic and need no new code. The sitemap, search, feeds, menus, webhooks, the Checks panel and redirects go through `content_types::all()` and `Page::url_in`, so the new type appears in them at its own address.

`content_types::CORE` holds the core's own types (pages and posts), and `all()` adds the switched-on modules' types and the current site's defined ones. The old `ALL` constant is deprecated: it lists the core's types only. Adding a core type is rarer; [the design](../content-types.md#adding-a-core-type) lists the steps.

**Field kinds** are a closed enum (`FieldKind`): text, long text, Markdown, number, toggle, date, choice, media, reference, link, colour and group; [the design](../content-types.md#field-kinds) lists their rules. The server checks every value against its type's fields and refuses keys the type doesn't declare.

**Types defined in the admin** are rows in `content_models`, built into `ContentType`s by [modules/pages/src/support/content_model.rs](../../modules/pages/src/support/content_model.rs). `content_types::find`, `of` and `all` include the current site's, so code that goes through them needs nothing new.

**Page fields from a module** use the same `Setting` declarations as module settings:

```rust
const PAGE_FIELDS: &[Setting] = &[
    Setting::toggle("featured", "Feature on the examples page"),
    Setting::text("subtitle", "Subtitle").help("A line shown under the title on the examples page."),
    Setting::choice("tone", "Tone", &[("calm", "Calm"), ("bold", "Bold")]),
];

// In the module's `impl PageHooks`:
fn page_fields(&self) -> &'static [Setting] {
    PAGE_FIELDS
}

// Reading them, in a handler or a hook:
let fields = cms_module_pages::hooks::fields::of(page.id, "examples").await?;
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
- [modules/pages/src/support/content_types.rs](../../modules/pages/src/support/content_types.rs), [modules/pages/src/admin/entries.rs](../../modules/pages/src/admin/entries.rs), [src/modules/page_fields.rs](../../src/modules/page_fields.rs)
