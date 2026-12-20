# The module API and its stability

From 1.0.0, what a module may rely on is covered by [Semantic Versioning](upgrading.md#versions). A minor or patch release won't break a module that uses only the **stable** parts below. Breaking one needs a major release. **Provisional** parts may change in a minor release. Any such change is listed under **Upgrade notes** in the [CHANGELOG](../CHANGELOG.md). Anything not listed here is internal.

[modules.md](modules.md) describes each part in detail. This page says what you can build on, then walks through writing a module.

## Stable

**Files and commands**
- `cms.modules.json`, and the manifest fields `name`, `description`, `version`, `cms`, `bundles`, `env`, `tables`, `requires` and `conflicts`.
- A module's folder layout: `Cargo.toml` (the crate `cms-module-<name>`), `src/lib.rs` with `pub static MODULE` whose `name()` is the folder's name, `database/migrations/`, `lang/<locale>/{site,admin,server}.json` and `tests/mod.rs`.
- `npm run module:add` (with a module name or a repository), `module:remove`, `module:list`, `module:preset`, `module:set`, `module:update`, `module:search`, `setup` and `make:module`, the `.source.json` a fetched module gets, `modules.registry.json`, and the presets `minimal` and `everything`. The contents of `blog` and `site` may grow in a minor release.

**The `Module` trait** ([src/modules/mod.rs](../src/modules/mod.rs))
- Its methods and their signatures:
  - `name`, `enabled`, `extend`, `routes`, `api_routes`, `channels`, `props`, `shared_props`, `props_for`, `share_image`;
  - `web_middleware`, `plain_cookies`, `exports`, `report`;
  - `page_middleware`, `cacheable_routes`, `traffic_tables`, `page_variant` (see [Response cache](features/response-cache.md#for-developers));
  - `csp`, `csp_reports`, `head`;
  - `permissions`, `permission_prefixes`, `settings`, `checks`, `tools`;
  - `notices`, `notice_choice` (see [Notifications](notifications.md));
  - `csp_now` (origins the CSP allows for this request, read from the database);
  - `configure`, `booted`, `site_scoped`, `site_overview`, `permission_text`;
  - the hooks that answer while running: `permissions_now`, `translations_now`, `translate_now`;
  - **deprecated since 2.6, removed in 3.0:** the methods that moved to the kernel's extension traits below. They keep working until then for a module that doesn't register the trait.

**The kernel's extension traits** (`cms_kernel::modules::…`, [src/modules/hooks.rs](../src/modules/hooks.rs)), registered with `extensions.add::<dyn AccountHooks>(self)` and so on ([The kernel's extension traits](modules.md#the-kernels-extension-traits)). They need no other module:
- `AccountHooks`: `personal_data`, `forget`, `reclaim`, `key_sign_in`, `account_choices`, `set_account_choice`;
- `MailHooks`: `restyle_mail` (see [Email templates](features/email.md#account-emails)), and `mail_templates`, `mail_audiences`, `send_template` (template email by key, for code that doesn't know which module sends it, such as plugins: `support::template_mail`);
- `TextHooks`: `sends_texts`, `send_text` (`support::texts`);
- `DashboardHooks`: `dashboard`, `overview_tiles`, `activity_link`;
- `SeedHooks`: `seed`, `demo`, `showcase`.
- `modules::{Extensions, hooks}`: how a module registers hooks that another module defines, and how that module asks for them ([src/modules/extensions.rs](../src/modules/extensions.rs)).

**The `PageHooks` trait** (`cms_module_pages::hooks::PageHooks`, [modules/pages/src/hooks/mod.rs](../modules/pages/src/hooks/mod.rs)), registered with `extensions.add::<dyn PageHooks>(self)` ([Page hooks](modules.md#page-hooks)). It's the pages module's, so a module that implements it depends on `cms-module-pages` and requires `pages`:
- `serves_home`, `content_types` (see [Content types](content-types.md#a-modules-own-type)), `page_fields`, `blocks`, `block_types` (the visual editor's form for a block), `content_checks`, `editor_panel`, `page_section`, `share_image`, `describe_page`, `language_addresses`, `slug_rules`;
- the hooks that answer while running: `block_now`, `is_block_now`, `block_types_now`, `page_fields_now`.

**The `MediaHooks` trait** (`cms_module_media::hooks::MediaHooks`, [modules/media/src/hooks.rs](../modules/media/src/hooks.rs)), registered with `extensions.add::<dyn MediaHooks>(self)` ([Media hooks](modules.md#media-hooks)). It's the media module's, so a module that implements it depends on `cms-module-media` and requires `media`:
- `media_uses` (with `MediaUse`) and `image_providers` (with `ImageProvider`, `Resize` and `CropPixels`).

**The `OauthHooks` trait** (`cms_module_oauth::hooks::OauthHooks`, [modules/oauth/src/hooks.rs](../modules/oauth/src/hooks.rs)), registered with `extensions.add::<dyn OauthHooks>(self)` ([OAuth hooks](modules.md#oauth-hooks)), for a module whose server takes the oauth module's tokens; it depends on `cms-module-oauth` and requires `oauth`:
- `oauth_resource`, `oauth_scopes`, `oauth_default_scope` and `oauth_consent` (told which `OauthClient` asks; with `Consent`, `ConsentScope` and `ConsentFuture`), and `tokens::authenticate` to check a request's token.

For all of these traits:
- New methods may be added in a minor release, always with a default that does nothing. So a module that implements only what it needs keeps compiling.
- What the core promises about each method in [modules.md](modules.md#the-rust-half). For example, props are namespaced under `modules.<name>`, and `personal_data` and `forget` are asked of every installed module.

**Kernel items** (`cms_kernel::…`)
- The types the hooks use: `modules::{Setting, Check, Level, Csp, escape, SectionFuture, Task, FlagFuture, Card, RestyleFuture, AccountChoice, ChoiceFuture, ChoicesFuture, TemplatesFuture, AudiencesFuture, SendFuture, VariantFuture}`, `modules::{traffic_tables, cacheable_routes, page_variant}` (what every module declares, together), `support::core_mail::{CoreMail, Restyled}`, `support::template_mail::{Template, Audience, To, TemplateMail}`, `modules::settings::{Kind, ModuleSettings, of}` and `support::html::escape`.
- **Core models:** `User`, `Role`, `Permission`, `Site` and `AuditLog`, their factories and policies, and the columns they have in 1.0. `User::verified_email()` is how a module matches data it keeps by email address.
- **Notices:** `notices::{Notice, Kind, Channel, Audience, send, recipients, wants}` and the kernel's kind keys (`notices::CHANGE_PROPOSED` and the others), how the kernel and modules tell people about something. See [Notifications](notifications.md).
- **Events:** the account events (`Registered`, `EmailVerified`, `Login`, `Logout`, `PasswordChanged` and the others in [src/events/mod.rs](../src/events/mod.rs)), and the content events `ContentChanged` and `PageSaved`. Also the `emit!` macro, and `Announced` with `announce(name, data, people)`, which tells plugins that something happened, naming people only as `Person::User` or `Person::Address` so plugins get a token instead ([events about people](features/plugins.md#events-about-people)).
- **Route guards:** `http::middleware::{require_permission, require_verified_email, require_staff_two_factor, require_password, forbid_while_impersonating}` (the last for account pages), `support::impersonation` (whether this session is staff viewing the site as a customer), `http::precognition`, and `routes::channels::is_staff` for broadcast channels.
- **Rendering:** `render_preview` in the pages module (`cms_module_pages::site::pages`), which renders a page as the site would (the previews module's links). It comes from the pages module, not the kernel, so a module that uses it requires `pages`.
- **Configuration:** `config::cms::AppRole`, `config::cms::Cms` for the site and admin addresses (`admin_url`, `site_url`), and the times in `config::schedule::ScheduleConfig`.
- **Site menus:** `support::menus::{SiteMenus, MenuLink}`, the shape the site layout draws from `modules.menus`.
- **Helpers:** `support::i18n` (`Bundle`, `translate`, `trans`, `translate_with`, `current`, `LocaleConfig`, `use_address_language`), `support::honeypot` and `support::turnstile` (bot checks for public forms), `support::audit::Entry`, `support::public_urls` (the SSRF guard), `support::fingerprint`, `support::content_cache` (`changed`, `changed_on_every_site`, `version_key`), `support::bots::is_bot`, `support::settings` (the site's settings) and `support::request_info::{without_tokens, has_token}`.
- **AI tools:** `tools::{Tool, Effect, ToolFuture, args, explain, limit}` (see [AI tools](#ai-tools)). Saving content the way the editors do is the pages module's: `cms_module_pages::support::editing::{Changes, Saved, create, update, trash}`, for a module that requires `pages`.

**Pages module items** (`cms_module_pages::…`, for a module with `cms-module-pages = { path = "../pages" }` in its Cargo.toml and `"requires": ["pages"]` in its manifest)
- **Models:** `models::{Page, PageStatus, PageTranslation, LocalizedPage, PageRevision, PageChange, Tag, page_path}`, their factories and policies, and the columns they have in 1.0.
- **Hooks' types:** `hooks::{Block, BlockType, BlockInput, Fields, Content, Problem}` and `hooks::fields::of` (`cms_kernel::pages::…` before 2.0).
- **Events:** `events::PageWentLive`, and the model events of its models (`Created<Page>`, `Updated<Page>` and the others).
- **Helpers:** `support::markdown`, `support::blocks`, `support::content_types` (posts and other content types: `ContentType::new`, `Field`, `FieldKind`, `Action`, `all`, `find`, `of`), `support::tags`, `support::content_checks`, `support::page_seo`, `support::addresses` (`LanguageAddresses`, `segment`, `locale_of`, `path`) and `support::slugs` (`SlugRules`, `Fallback`, `generate`, `from_title`).

**Testing** (the site crate, `app::…`)
- `app::testing::{configure, with_module, staff_with, sudo, set_module_setting}`. These install the site's modules in every test application; the kernel's own `cms_kernel::testing` has none, so module tests use `app::testing`.
- `#[cfg(module = "<name>")]`: each installed module sets this cfg in the site crate, so a test (or a helper, or an import) that needs a module the tested one doesn't require is left out of builds without it, such as `#[cfg(module = "pages")]` on a test that creates a page. The admin panel is a module too: a test that opens an `/admin` screen, or calls a helper that does, carries `#[cfg(module = "admin")]` (gate a file of them at its `mod` line), because the `minimal` and `headless` presets run the tests without it.

**Frontend**
- Pages in `resources/js/<bundle>/pages/`.
- `resources/js/admin/nav.ts` (`ModuleNav`), `DashboardCard.vue` (`data` prop), `EditorPanel.vue` (`data` and `page-id` props), `EditingSession.vue` (`page` and `data` props; shares the page editor, see `editing_session`) and `HeaderItem.vue` (no props; an item in the admin's top bar).
- `resources/js/site/PageSection.vue` (`data` prop), `resources/js/site/FooterItem.vue` (no props; an item in the site's footer) and `resources/js/site/settings-nav.ts` (`ModuleSettingsNav`).
- The shared props `auth`, `modules.<name>` and `locale`.
- The `@/shared/…` helpers `useI18n` and `route`.

**Data and routes**
- Migration file names: a migration that has run is never renamed.
- Permission keys and setting keys. A rename comes with a data migration, so roles and saved settings carry over.

## Provisional

These are still in the kernel and may become modules in 1.x. A minor release may move or change them, and the CHANGELOG then says how to update. When a feature becomes a module, it's installed by default, so a site keeps it:
- **Features:** the page SEO fields, and the check for links to the site's own pages.
- **Their models and helpers:** `support::seo` and `support::content_checks` (its `Content` and `Problem` types are stable, above).
- **Other models:** the page models besides `Page` (revisions, locks, translations, changes, redirects: `PageRedirect`), and the media folders.
- **Content helpers the importer uses:** `support::{images, responsive_images, page_paths, tags}` and `content_checks::Draft`.
- **`modules::routing()`:** the switched-on modules, for a `routes` hook that depends on the others (the pages module leaves `/` to one that serves the home page).
- **The API module's hooks** (2.1): `cms_module_api::v1` for routes under `/api/v1` behind the token guard, `scopes::{ApiHooks, Scope}` for a module's own scopes (registered with `extensions.add::<dyn ApiHooks>(self)`), and `guard::require_scope` ([API](features/api.md#for-developers)). They may change while the rest of 2.1's write API lands.
- **The pages module's content operations** (2.1): `cms_module_pages::tools::{run, summary, edit, translate_item}`, which the API's content endpoints share with the AI tools, and `translating::save_for_review`.

A module that needs one of these should say so in its README.

## Not part of the API

- Anything else under `cms_kernel::`, such as the kernel's other handlers, its other `support` helpers, and `routes`.
- Core Vue pages and components, and core route names.
- The exact HTML of core pages.

If you need one of these, ask for a hook instead.

## Writing a module

1. **Scaffold it:** `npm run make:module -- reviews --description="Reader reviews under each page"`. This writes `modules/reviews/` with:
   - an on/off setting (`REVIEWS_ENABLED`);
   - a site page, an admin page and a sidebar entry;
   - translations and passing tests.

   It also installs the module. `--site` or `--admin` makes only one half.
2. **Add data:** `npm run make:model -- reviews body:text page_id:int --module=reviews` writes the migration and the model. Add its table to `"tables"` in `module.json`.
3. **Add admin screens:** `npm run make:resource -- reviews --module=reviews` adds a CRUD resource. Give the permission a key named for the module (`reviews.manage`), list it in `permissions()`, and guard the routes as [modules.md](modules.md#permissions) shows.
4. **Plug into the core** with hooks rather than editing kernel files:
   - `page_section` shows the reviews under a page;
   - `dashboard` (in `DashboardHooks`) adds a card with the newest reviews;
   - `personal_data` and `forget` (in `AccountHooks`) cover what you keep about people;
   - `csp` declares any origin your pages need;
   - `tools` lets AI assistants list and moderate reviews ([AI tools](#ai-tools)).
5. **Test it** in `tests/mod.rs`, with these as a minimum:
   - one test with the module on, and one with `with_module("reviews", false)` showing its routes return 404;
   - a test that `personal_data` and `forget` cover what you store.
6. **Run the checks** in [testing.md](testing.md). Then run `npm run module:remove reviews` and check that the site still builds and passes its tests without it. Add the module back afterwards.
7. **Set `cms`** to the major version you built against (`>=2.0.0, <3.0.0`; the generator fills this in). The build refuses a CMS version outside it.

8. **Publish it**, if other sites should use it: put the contents of `modules/reviews/` at the root of a repository of its own and tag releases (`v1.0.0`). Sites add it with `npm run module:add github:you/cms-reviews#v1.0.0`. Its `Cargo.toml` keeps the workspace settings (`version.workspace = true`, `cms-kernel.workspace = true` and so on), since it builds inside each site's workspace. To list it in `modules.registry.json`, open a pull request on the CMS.

The first-party modules in [modules/](../modules) are working examples of each hook:
- `previews` for `editor_panel`;
- `contact` for `personal_data` and `forget`;
- `redirects` for `web_middleware`;
- `response_cache` for `page_middleware`, and `pages`, `analytics` and `feature_flags` for `cacheable_routes`, `traffic_tables` and `page_variant`;
- `analytics` for `dashboard`;
- `web_app` for `head`;
- `api` for `api_routes` and `settings-nav.ts`;
- `comments` for `tools`.

## AI tools

The mcp module ([ai-assistants.md](ai-assistants.md)) offers AI assistants the kernel's tools and those of every switched-on module. A module lists its tools in `fn tools(&self) -> &'static [Tool]`. Each `cms_kernel::tools::Tool` has these fields:

| Field | What it is |
| --- | --- |
| `name` | `snake_case`, unique, starting with the module's name: `reviews_list` |
| `title`, `description` | Shown to the person and to the assistant. Say what the tool does and when to use it. |
| `input` | The JSON Schema of the arguments, as JSON text (`r#"{"type":"object","properties":{…}}"#`) |
| `effect` | `Effect::Read`, `Write` or `Remove`. Only connections allowed to change things get `Write` and `Remove` tools. |
| `permission` | `Some(Permission::…)`: offered only to people who hold it. Only staff get tools at all. |
| `run` | `fn(&User, Value) -> ToolFuture`, usually a closure that boxes an async function: `Box::pin(list(user, args))` |

Inside `run`:
- read the arguments with `tools::args::<T>(args)?`. A struct with `#[serde(deny_unknown_fields)]` and `Option`s works well;
- cap list sizes with `tools::limit`;
- stay on the current site;
- check the record itself with the module's policy, as its handler does. The permission only decides whether the tool is offered;
- record changes with `audit::Entry`. They are marked as done through the assistant;
- return JSON the assistant can read: ids, titles, dates and statuses, never hashes or secrets.

Errors reach the assistant as text (`tools::explain`). Validation errors name their fields, and a 403 or 404 says the thing isn't there or isn't allowed.

Test tools by calling `cms_kernel::tools::call(&user, &laravel::config(), true, "reviews_list", json!({}))` in the module's `tests/mod.rs`.

A tool does what an admin screen does, so they share the code: put the work in a function with no HTTP types, which the handler and the tool both call (the menus module's `menu_items::add` is an example), rather than repeating its checks in the tool.

Every module in this repository offers tools, or is listed with its reason under "Modules without tools" in [ai-assistants.md](ai-assistants.md#modules-without-tools); a test checks. Modules fetched from elsewhere aren't held to it, but an assistant can only reach what their tools offer.
