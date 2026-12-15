# The module system

A module is an optional feature kept apart from the core: its Rust code, Vue pages, translations, migrations and tests live together in `modules/<name>/`, and one line in `cms.modules.json` installs it. Every feature on the module pages of this guide is one. Install only what a site needs; the rest isn't compiled in.

## In the admin

**See what's installed.** Open **Admin → Modules** (needs `system.manage`). Each module shows its description, **Version :version, for CMS :cms**, whether it's **On** or **Off**, which setting switches it (**Switched on by**), its **Checks**, **Permissions**, **Tables** and a link to its **Settings**. The page is read-only: modules are added and removed on the command line, then the site is rebuilt.

**Change a module's settings.** Open **Admin → Settings** and pick the module under **Module settings**, or follow **Settings** on Admin → Modules. Change the values and press **Save settings**. This needs `settings.manage`.

**Grant a module's permissions.** Open **Admin → Roles**, edit a role and tick the module's permissions, listed under the module's name. Admins hold them all already.

## Settings

| Setting | Default | Effect |
| --- | --- | --- |
| `<NAME>_ENABLED` | per module, usually `true` | Switches an installed module off without removing it: no routes, channels, sidebar entry or AI tools. Some modules also skip their scheduled tasks. `EXAMPLES_ENABLED` defaults to `false` |
| `cms.modules.json` | the `everything` list | Which modules are installed (compiled in), and the CMS version that wrote the list (`cms_version`; the module commands keep it, see [upgrading to 2.0](../upgrading.md#upgrading-a-1x-site-to-20)) |

Each module's own settings are listed on its page in this guide and in [configuration.md](../configuration.md#modules).

## For developers

**Add, remove and list modules**

```sh
npm run module:list                  # what's in modules/, and what's installed
npm run module:add newsletter        # install one (and what it requires)
npm run module:remove newsletter     # uninstall; the folder and its tables stay
npm run module:set forms,mcp         # exactly these, plus what they require
```

Adding or removing edits `cms.modules.json`, the site's dependencies and the workspace's `default-members` in `Cargo.toml`, `tsconfig.json` and `.env.example`, and regenerates the TypeScript types and routes. Restart `npm run dev` afterwards. A module's tables stay after removal, since migrations only go forward; `module:remove` names them.

**Presets.** A preset is a starting list of modules ([scripts/lib/presets.mjs](../../scripts/lib/presets.mjs)):

| Preset | Modules |
| --- | --- |
| `minimal` | None: signing in and the kernel's services, without the admin panel, account screens, pages or the media library |
| `blog` | admin, accounts, media, pages, menus, search, consent, fonts, image_providers, passkeys, magic_links, social_login, og_images, comments, reports, feeds, seo, sitemap, content_checks, calendar, previews, analytics, link_checker, redirects, routes, rate_limits, import, csp_reports, response_cache |
| `site` | admin, accounts, media, pages, menus, search, consent, fonts, image_providers, passkeys, magic_links, social_login, og_images, forms, email, newsletter, feeds, seo, sitemap, content_checks, calendar, previews, analytics, link_checker, redirects, routes, rate_limits, csp_reports, response_cache |
| `headless` | pages, media, api: content for your own frontend through the read-only API, with no admin panel ([your own admin](../custom-admin.md) or code writes it) |
| `everything` | Every module in `modules/` |

```sh
npm run setup                                   # asks for a preset, then lets you tick modules
npm run setup -- --preset blog --with forms     # for scripts
npm run setup -- --modules forms,analytics      # an exact list
npm run module:preset site                      # switch an existing site to a preset
```

`setup` also writes `.env` with a fresh `APP_KEY` if there is none, and runs the migrations unless `--no-migrate`. It never overwrites an existing `.env`.

**Modules from other repositories.** A module can live in its own repository, with `module.json`, `Cargo.toml` and `src/` at its root:

```sh
npm run module:add github:acme/cms-reviews           # the default branch
npm run module:add github:acme/cms-reviews#v1.2.0    # a tag or branch; any git URL works too
npm run module:update reviews                        # fetch the same tag or branch again
npm run module:update reviews v1.3.0                 # move to another tag
npm run module:search gallery                        # search modules.registry.json
```

The module is cloned into `modules/<name>/` and committed with the site. `modules/<name>/.source.json` records where it came from and which commit. `module:update` refuses while the folder has uncommitted changes, and refuses a repository whose module has another name. The registry, [modules.registry.json](../../modules.registry.json), pins each entry to a commit, and a module added from it must be that commit.

**Write a module.** Start from the generator, then add hooks:

```sh
npm run make:module -- reviews --description="Reader reviews under each page"
npm run make:model -- reviews body:text page_id:int --module=reviews
cargo test --test modules reviews
```

`make:module` writes `modules/reviews/` with a `module.json` (and its `REVIEWS_ENABLED` setting), `src/lib.rs`, a site page, an admin page, a sidebar entry, translations and tests, then installs it. See [Generators](generators.md).

`module.json` declares the module:

```json
{
    "name": "reviews",
    "description": "Reader reviews under each page.",
    "version": "1.0.0",
    "cms": ">=2.0.0, <3.0.0",
    "bundles": ["site", "admin"],
    "env": { "REVIEWS_ENABLED": { "default": "true", "description": "Show reviews and Admin → Reviews." } },
    "tables": ["reviews"],
    "requires": [],
    "conflicts": []
}
```

The Rust half exports `pub static MODULE`, a value implementing `Module` ([src/modules/mod.rs](../../src/modules/mod.rs)). Every hook has a default that does nothing, so implement only what you need. A sketch with the common hooks, each copied from a module that uses it (`Review` stands for the model `make:model` wrote):

```rust
use laravel::config::{Config, Section};
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::models::{Permission, User};
use cms_module_pages::models::Page;
use cms_kernel::modules::{Card, Check, Csp, Extensions, Module, SectionFuture, Setting, Task, escape};
use cms_module_pages::hooks::{Block, Fields, PageHooks};
use cms_kernel::support::i18n::Bundle;

use crate::models::Review;

pub static MODULE: Reviews = Reviews;
pub struct Reviews;

pub const MANAGE: Permission = Permission::Module("reviews.manage");

#[derive(Debug, Clone, Section)]
pub struct ReviewsConfig {
    #[env("REVIEWS_ENABLED", default = true)]
    pub enabled: bool,
}

const SETTINGS: &[Setting] = &[
    Setting::text("heading", "Heading").default("Reviews"),
    Setting::number("per_page", "Reviews per page", 5, 50, "10"),
];

const PAGE_FIELDS: &[Setting] = &[Setting::toggle("reviews", "Show reviews on this page")];

const BLOCKS: &[Block] = &[Block {
    kind: "rating",
    render: rating,
    classes: &[("p", &["reviews-rating"])],
}];

fn rating(source: &str) -> String {
    let fields = Fields::parse(source);
    format!(r#"<p class="reviews-rating">{}</p>"#, escape(fields.get("stars").unwrap_or_default()))
}

impl Module for Reviews {
    fn name(&self) -> &'static str {
        "reviews"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ReviewsConfig>().enabled
    }

    /// Registers the page hooks below.
    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn PageHooks>(self);
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage reviews")]
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    /// A card on the admin overview, shown by resources/js/admin/DashboardCard.vue.
    fn dashboard(&self, user: &User) -> Option<Card> {
        let user = user.clone();
        Some(Box::pin(async move {
            if !user.can_do(MANAGE).await? {
                return Ok(None);
            }
            Ok(Some(json!({ "total": Review::query().count().await? })))
        }))
    }

    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let reviews = Review::query().filter(Review::user_id.eq(user.id)).get().await?;
            Ok((!reviews.is_empty()).then(|| json!(reviews)))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            Review::query().filter(Review::user_id.eq(user.id)).delete().await?;
            Ok(())
        })
    }

    fn csp(&self, bundle: Bundle) -> Csp {
        match bundle {
            Bundle::Site => Csp { img: vec!["https://avatars.example.com".to_owned()], ..Csp::default() },
            Bundle::Admin => Csp::default(),
        }
    }

    fn checks(&self, config: &Config) -> Vec<Check> {
        match config.app.debug {
            true => vec![Check::warning("reviews are cached for an hour outside debug mode")],
            false => Vec::new(),
        }
    }
}

/// What the module adds to pages, registered in `extend` above.
impl PageHooks for Reviews {
    fn page_fields(&self) -> &'static [Setting] {
        PAGE_FIELDS
    }

    fn blocks(&self) -> &'static [Block] {
        BLOCKS
    }

    /// Shown under each live page by resources/js/site/PageSection.vue.
    fn page_section<'a>(&'a self, page: &'a Page) -> SectionFuture<'a> {
        Box::pin(async move {
            let reviews = Review::query().filter(Review::page_id.eq(page.id)).get().await?;
            Ok(Some(json!({ "reviews": reviews })))
        })
    }
}
```

Read settings and page fields in handlers:

```rust
let settings = cms_kernel::modules::settings::of("reviews".to_owned()).await?;
let per_page = settings.number("per_page");

let fields = cms_module_pages::hooks::fields::of(page.id, "reviews").await?;
let shown = fields.toggle("reviews");
```

Guard admin routes with the core's middleware plus your permission, as `modules/comments/src/lib.rs` does:

```rust
fn routes(&self, route: &mut Router, role: AppRole) {
    if role.serves_admin() {
        route
            .prefix("/admin/reviews")
            .middleware((
                Authenticate,
                require_permission(Permission::AdminAccess),
                require_permission(MANAGE),
                require_verified_email,
                require_staff_two_factor,
            ))
            .group(|route| {
                route.get("/", admin::index);
            });
    }
}
```

AI assistant tools go in `fn tools(&self) -> &'static [cms_kernel::tools::Tool]`; [webhooks](webhooks.md) has the smallest one ([modules/webhooks/src/tools.rs](../../modules/webhooks/src/tools.rs)). A module's `checks` show on Admin → Modules, on Admin → System, in the startup logs and in `cargo run -- doctor`, where an error makes it fail.

Test a module in `modules/<name>/tests/mod.rs` with `app::testing::with_module("reviews", false)` for the switched-off case, and `staff_with(&["admin.access", "reviews.manage"])` for a user with exactly those permissions ([Writing tests](writing-tests.md)).

## Limits and gotchas

- A module listed in `cms.modules.json` but missing, listed twice, or made for another CMS version (its `cms` range) fails both builds with a message naming it.
- `module:add` adds what a module `requires` first; `module:remove` refuses while another installed module requires it. The forms module requires contact.
- Props are only under `modules.<name>`, so a module can't replace a core prop. Never name a page prop like a shared one (`auth`, `modules`, `locale`…).
- `csp()` accepts only `https://host`, `https://host:port` and `https://*.domain.tld`; anything else is dropped with a warning.
- Permission keys must start with the module's name and a dot, and block classes with the module's name and a dash; others are dropped with a warning.
- Blocks and page fields keep working while a module is switched off, so content doesn't change shape with an env var. Once the module is removed, its fences show as code.
- A module from someone else runs with the site's full access to its data. Read it before deploying it.

## See also

- [Modules](../modules.md) for every hook and manifest field, and [The module API](../module-api.md) for what stays stable through 1.x
- MOD rules in [Business rules](../business-rules.md#modules)
- [src/modules/mod.rs](../../src/modules/mod.rs), [scripts/modules.mjs](../../scripts/modules.mjs), [scripts/setup.mjs](../../scripts/setup.mjs), [scripts/lib/presets.mjs](../../scripts/lib/presets.mjs)
