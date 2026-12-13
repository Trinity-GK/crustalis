//! Modules: optional features that live in `modules/<name>/` and switch on with one line in
//! `cms.modules.json` (`npm run module:add <name>`). See docs/modules.md.
//!
//! A module is a crate (`cms-module-<name>`) that uses the kernel as `cms_kernel::…`; the site
//! (`app/`) installs the modules it lists with [`install`]. Each hands the kernel a [`Module`], and
//! the kernel asks every installed module for its routes, broadcast channels, web middleware, shared
//! props, overview cards, the origins its pages need in the content security policy and where
//! violations are reported, its version of the account emails, the permissions it adds to the roles editor and the settings staff edit
//! under Admin → Settings, the blocks it adds to page bodies, the fields it adds to pages and the
//! sections it shows under them. Anything else (events, commands, schedules, config sections,
//! ts-rs types) is discovered like the kernel's own. The frontend half (pages, admin navigation, translations) is
//! wired up by resources/js/vite/modules.ts from the same list.

pub mod page_fields;
pub mod settings;

use std::sync::OnceLock;

use laravel::broadcast::Channels;
use laravel::config::Config;
use laravel::http::MiddlewareGroup;
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::config::cms::AppRole;
use crate::http::handlers::pages::Crumb;
use crate::models::{LocalizedPage, Permission, User};
use crate::support::i18n::Bundle;

pub use crate::support::blocks::{Block, BlockInput, BlockType, Fields, escape};
pub use crate::support::content_checks::{Content, Problem};
pub use settings::Setting;

/// The modules compiled into the site, handed over by the app crate before the application starts
/// (its build.rs writes the list from cms.modules.json). The kernel alone has none.
pub struct Registry {
    pub modules: &'static [&'static dyn Module],
    /// Each module's `module.json`, by name.
    pub manifests: &'static [(&'static str, &'static str)],
    /// Each module page's Vite entry: bundle, component and entry path.
    pub pages: &'static [(&'static str, &'static str, &'static str)],
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();

/// Register the site's modules. The first registration wins, so tests can build many applications.
/// Each module's `name()` must be its folder's (the manifest's) name, and unique: config, routes,
/// translations and settings are all found by it, so a mismatch would quietly lose them.
pub fn install(registry: Registry) {
    // build.rs lists the modules and their manifests in the same order.
    for (index, module) in registry.modules.iter().enumerate() {
        let name = module.name();
        if let Some((folder, _)) = registry.manifests.get(index) {
            assert_eq!(
                *folder, name,
                "Module::name() of modules/{folder} must return its folder's name"
            );
        }
        assert!(
            registry.modules[..index].iter().all(|earlier| earlier.name() != name),
            "two modules are named \"{name}\""
        );
    }
    let _ = REGISTRY.set(registry);
}

fn registry() -> &'static Registry {
    REGISTRY.get_or_init(|| Registry {
        modules: &[],
        manifests: &[],
        pages: &[],
    })
}

/// Each installed module's `module.json`, by name.
pub fn manifests() -> &'static [(&'static str, &'static str)] {
    registry().manifests
}

/// What a module adds to the core. Every method has a default, so a module implements only what it uses.
pub trait Module: Sync {
    /// The module's folder name, also the key of its shared props.
    fn name(&self) -> &'static str;

    /// Adds to each application's configuration when it's built (whether the module is on or
    /// not), such as state the module keeps per application with `config.set`, read back with
    /// `laravel::config().get::<T>()`. Tests build many applications in one process, so state
    /// kept here stays apart where a `static` would be shared.
    fn configure(&self, _config: &mut Config) {}

    /// Runs once the application has booted, while the module is on: load what it keeps in
    /// memory, or start a task that keeps it current (`laravel::task::spawn`). Before `migrate`
    /// its tables may not exist yet, so an error here should be logged, not returned.
    fn booted<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async {})
    }

    /// Whether the module is switched on in this configuration (an installed module can still be
    /// off, such as the examples without `EXAMPLES_ENABLED`). A module that's off adds no routes
    /// or channels.
    fn enabled(&self, _config: &Config) -> bool {
        true
    }

    /// Web routes, registered with the core's after the site and admin pages. `role` says which
    /// service is running: site routes only where it serves the site, admin routes only where it
    /// serves the admin.
    fn routes(&self, _route: &mut Router, _role: AppRole) {}

    /// Who may listen to the module's private and presence broadcast channels.
    fn channels(&self, _channels: &mut Channels) {}

    /// Shared props for every page of `bundle`, as `modules.<name>` (never top-level, so a module
    /// can't shadow a core prop). `None` leaves the key out.
    fn props(&self, _bundle: Bundle) -> Option<Value> {
        None
    }

    /// Shared props that need the database or the visitor's language, such as the site's menus:
    /// merged into `modules.<name>` alongside [`props`](Self::props). Only asked while the module
    /// is on, on every page of `bundle`, so cache what it reads (`support::content_cache`).
    fn shared_props<'a>(&'a self, _bundle: Bundle, _locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Middleware for every web request, run right after the site is resolved, so it wraps the
    /// account check, imported redirects, the locale, Inertia and the handler (src/app.rs).
    /// Installed modules add theirs whether they're on or not, so each middleware checks for itself.
    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new()
    }

    /// A card on the admin overview for `user`, shown by the module's
    /// `resources/js/admin/DashboardCard.vue` with the data as its `data` prop. `None`, or a future
    /// that yields `None`, leaves the card out (check permissions here). Only asked while the
    /// module is on.
    fn dashboard(&self, _user: &User) -> Option<Card> {
        None
    }

    /// The data for the module's panel in the page and entry editors, which its
    /// `resources/js/admin/EditorPanel.vue` gets as its `data` prop, with the page's id as
    /// `page-id`. `None` leaves it off that page. Check permissions here.
    fn editor_panel<'a>(&'a self, _page: &'a crate::models::Page, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// What the module keeps about `user` (by their id or email address), added to their data
    /// export (Settings → Your data) under the module's name. `None` when it keeps nothing. Never
    /// include secrets such as tokens. Asked of every installed module, switched on or not, since
    /// the data stays either way.
    fn personal_data<'a>(&'a self, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Deletes what the module keeps about `user`, just before they delete their own account. Asked
    /// of every installed module, switched on or not.
    fn forget<'a>(&'a self, _user: &'a User) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Fills the module's own tables with fake data for showcase mode (`SHOWCASE_MODE`), so its
    /// admin screens look used. Runs once, after the kernel's showcase content (the demo accounts,
    /// pages and posts) exists. Asked of every installed module.
    fn showcase(&self) -> Task<'_> {
        Box::pin(async { Ok(()) })
    }

    /// Removes the ways to sign in that the module keeps for `user` (linked accounts, say), when the
    /// owner of their address takes back an account someone else made with it (`User::reclaim`).
    /// Asked of every installed module, switched on or not.
    fn reclaim<'a>(&'a self, _user: &'a User) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Whether `user` has a way in that proves two factors on its own, such as a passkey (the
    /// device, and the fingerprint or PIN that unlocks it). Staff with one don't owe an authenticator
    /// app in a session that signed in with it (`User::owes_two_factor`). Asked of switched-on modules.
    fn key_sign_in<'a>(&'a self, _user: &'a User) -> FlagFuture<'a> {
        Box::pin(async { Ok(false) })
    }

    /// A share image (`og:image`) the module draws, as a path or URL: for `page`, a live page with
    /// no image of its own, or for the site with `None`. The first switched-on module that answers
    /// wins; with none, pages without their own image have none.
    fn share_image(&self, _page: Option<&LocalizedPage>) -> Option<String> {
        None
    }

    /// Adds to the head of the home page (`page` is `None`) or of a live page, whose `trail` is the
    /// pages above it: structured data for search results, say. Not asked for drafts staff preview.
    fn describe_page<'a>(&'a self, _page: Option<&'a LocalizedPage>, _trail: &'a [Crumb]) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// The path browsers should report policy violations to (`report-uri`, and `report-to` through
    /// `Reporting-Endpoints`), on both services. The first switched-on module that names one wins;
    /// with none, the policy asks for no reports.
    fn csp_reports(&self) -> Option<&'static str> {
        None
    }

    /// Routes under `/api`, on the services `role` serves, like [`Module::routes`] for the web.
    fn api_routes(&self, _route: &mut Router, _role: AppRole) {}

    /// Tags for the `<head>` of every page of `bundle`, such as a web app manifest link: fixed HTML
    /// the module writes, never built from input. Only added while the module is switched on.
    fn head(&self, _bundle: Bundle) -> &'static str {
        ""
    }

    /// Origins the module's pages load from or send to, added to the content security policy of
    /// `bundle` while the module is switched on. Only `https://host`, `https://host:port` and
    /// `https://*.domain.tld` are accepted; anything else is left out with a warning.
    fn csp(&self, _bundle: Bundle) -> Csp {
        Csp::default()
    }

    /// Origins the content security policy allows for this request on top of [`csp`](Self::csp),
    /// for ones read from the database, such as the consent module's active third-party scripts.
    /// Only `https://` origins are kept. Asked on every page while the module is on, so cache.
    fn csp_now<'a>(&'a self, _bundle: Bundle) -> std::pin::Pin<Box<dyn Future<Output = Csp> + Send + 'a>> {
        Box::pin(async { Csp::default() })
    }

    /// Permissions the module adds to the roles editor, each with its label (translated like the
    /// core's, so add it to the module's `lang/<locale>/server.json`). Each is a
    /// `Permission::Module` keyed `<module>.<what>`, such as `Permission::Module("reviews.manage")`;
    /// others are left out with a warning. Admins hold them all, other roles once granted.
    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[]
    }

    /// Permissions known only while the application runs, such as those of plugins switched on
    /// for the current site, each with its label. A key the core or a module already uses is left
    /// out. Asked whenever permissions are listed or checked, so answer from memory.
    fn permissions_now(&self) -> Vec<(Permission, &'static str)> {
        Vec::new()
    }

    /// Interface strings known only while the application runs, such as a plugin's, translated
    /// into `locale` for `bundle`'s frontend and the server's own messages. The core's and modules'
    /// files win. Asked on every page, so answer from memory.
    fn translations_now(&self, _locale: &str, _bundle: Bundle) -> Vec<(String, String)> {
        Vec::new()
    }

    /// One of those strings translated into `locale` for the server's messages, if the module
    /// knows it. Asked for every string the files don't translate, so look it up in memory.
    fn translate_now(&self, _locale: &str, _text: &str) -> Option<String> {
        None
    }

    /// Settings staff with `settings.manage` edit under Admin → Settings, read with
    /// [`settings::of`]. Keys are lowercase letters, digits and `_`.
    fn settings(&self) -> &'static [Setting] {
        &[]
    }

    /// Blocks authors write in page bodies as fenced blocks, like the core's `hero`. Each kind is
    /// lowercase letters, digits, `_` and `-`, and may not reuse a core or another module's kind.
    /// The HTML goes through the page sanitizer; see [`Block`].
    fn blocks(&self) -> &'static [Block] {
        &[]
    }

    /// The HTML of a block known only while the application runs, such as a plugin's, for a fence
    /// named `kind`; `None` when the module has no such block. Core and [`blocks`](Self::blocks)
    /// kinds win. The HTML goes through the page sanitizer.
    fn block_now(&self, _kind: &str, _source: &str) -> Option<String> {
        None
    }

    /// How the admin's visual editor offers the module's [`blocks`](Self::blocks): a menu name, an
    /// icon and a form per block. A block left out is still offered, edited as its fence's text.
    fn block_types(&self) -> Vec<BlockType> {
        Vec::new()
    }

    /// Like [`block_types`](Self::block_types), for the [`block_now`](Self::block_now) blocks known
    /// only while running.
    fn block_types_now(&self) -> Vec<BlockType> {
        Vec::new()
    }

    /// Whether `kind` is one of the module's [`block_now`](Self::block_now) blocks. Asked for every
    /// fence that isn't a core or module block, so answer from memory; by default it renders the
    /// block with no lines to find out.
    fn is_block_now(&self, kind: &str) -> bool {
        self.block_now(kind, "").is_some()
    }

    /// Extra fields on every page, edited in a section of the page form under the module's name
    /// and read with [`page_fields::of`]. The same kinds and keys as [`Module::settings`].
    fn page_fields(&self) -> &'static [Setting] {
        &[]
    }

    /// Groups of page fields added while the application runs, such as each plugin's: a name that
    /// is stored and read like a module's (it mustn't be one), the form section's title, and the
    /// fields. Asked whenever the page form, a save or the site needs them.
    fn page_fields_now(&self) -> Vec<page_fields::Group> {
        Vec::new()
    }

    /// The data for the module's section under `page` on the site, which the module's
    /// `resources/js/site/PageSection.vue` gets as its `data` prop (comments, for example). `None`
    /// leaves it off that page. Asked on every view of a live page and never cached; the section
    /// reads who's signed in from the shared props.
    fn page_section<'a>(&'a self, _page: &'a crate::models::Page) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Configuration problems, reported like the core's own: logged at startup, listed by `doctor`
    /// and on Admin → System. An error makes `doctor` fail. Only asked while the module is on.
    fn checks(&self, _config: &Config) -> Vec<Check> {
        Vec::new()
    }

    /// Problems in a page or entry before it's published, listed in the editor's Checks panel with
    /// the core's (see `support::content_checks`). `content.html` is the body as the site renders
    /// it; put the module's message and hint in its `lang/<locale>/server.json`.
    fn content_checks(&self, _content: &Content) -> Vec<Problem> {
        Vec::new()
    }

    /// Tools an AI assistant may call through the mcp module, as the person who connected it (see
    /// `crate::tools`). Names start with the module's name; each tool checks what it touches.
    /// Only offered while the module is on.
    fn tools(&self) -> &'static [crate::tools::Tool] {
        &[]
    }

    /// The sorts of notice the module sends with `notices::send`, listed in each person's notification
    /// settings. Keys start with the module's name, such as `comments.new`.
    fn notices(&self) -> &'static [crate::notices::Kind] {
        &[]
    }

    /// Content types the module adds (docs/content-types.md). Each is stored as pages are, gets an
    /// admin list and editor at `/admin/content/{key}` and a sidebar entry for people who may view
    /// it, and is served on the site at `/{prefix}`, `/{prefix}/{slug}` and
    /// `/{locale}/{prefix}/{slug}`.
    fn content_types(&self) -> &'static [crate::support::content_types::ContentType] {
        &[]
    }

    /// `user`'s own choice of whether to get notices of `kind` by `channel`, for the module that
    /// stores people's choices (the notifications module). `None` when it has none, and the kind's
    /// default applies. Only asked while the module is on.
    fn notice_choice<'a>(
        &'a self,
        _user: &'a User,
        _kind: &'static str,
        _channel: crate::notices::Channel,
    ) -> ChoiceFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Whether the module serves the site's home page. The core then leaves `/` out, and the module
    /// adds it in [`Module::routes`] where `role.serves_site()`. Only one enabled module should.
    fn serves_home(&self) -> bool {
        false
    }

    /// Route parameters naming rows of this module's per-site tables. A request on one site naming
    /// another site's row is answered 404 before any handler runs (docs/multi-site.md).
    fn site_scoped(&self) -> &'static [crate::support::sites::Scoped] {
        &[]
    }

    /// Image services the module adds, chosen with `IMAGE_PROVIDER` by name (docs/features/
    /// responsive-images.md). They work while the module is installed, whatever its own switch says.
    fn image_providers(&self) -> &'static [&'static dyn crate::support::image_providers::ImageProvider] {
        &[]
    }

    /// What it offers `user` about their account, such as a newsletter: an unticked box on the
    /// sign-up form (`user` is `None` there) and a switch under Settings → Account, set as `on`.
    fn account_choices<'a>(&'a self, _user: Option<&'a User>) -> ChoicesFuture<'a> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Records `user`'s answer to its account choice `key`.
    fn set_account_choice<'a>(&'a self, _user: &'a User, _key: &'a str, _on: bool) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Its own version of an account email (`support::core_mail`), or `None` to leave it to the
    /// next module or the built-in one. An error sends the built-in one.
    fn restyle_mail<'a>(&'a self, _mail: &'a crate::support::core_mail::CoreMail) -> RestyleFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// The email templates it offers on the current site, for code that sends by key, such as
    /// plugins (`support::template_mail`).
    fn mail_templates(&self) -> TemplatesFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// The audiences of people who consented to marketing email it offers on the current site.
    fn mail_audiences(&self) -> AudiencesFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Sends a template email it can send, and how many emails that queues; `None` leaves it to
    /// the next module.
    fn send_template<'a>(&'a self, _mail: &'a crate::support::template_mail::TemplateMail) -> SendFuture<'a> {
        Box::pin(async { Ok(None) })
    }
}

/// What [`Module::mail_templates`] returns.
pub type TemplatesFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Vec<crate::support::template_mail::Template>>> + Send + 'a>>;

/// What [`Module::mail_audiences`] returns.
pub type AudiencesFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Vec<crate::support::template_mail::Audience>>> + Send + 'a>>;

/// What [`Module::send_template`] returns.
pub type SendFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<u64>>> + Send + 'a>>;

/// Something a module offers people about their account ([`Module::account_choices`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountChoice {
    /// Unique within the module.
    pub key: &'static str,
    /// In English; translated where it's shown.
    pub label: &'static str,
    pub on: bool,
}

/// What [`Module::account_choices`] returns.
pub type ChoicesFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Vec<AccountChoice>>> + Send + 'a>>;

/// What [`Module::restyle_mail`] returns.
pub type RestyleFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<crate::support::core_mail::Restyled>>> + Send + 'a>>;

/// What [`Module::key_sign_in`] returns.
pub type FlagFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<bool>> + Send + 'a>>;

/// Work a hook does that yields nothing, such as [`Module::forget`].
pub type Task<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<()>> + Send + 'a>>;

/// What [`Module::notice_choice`] returns.
pub type ChoiceFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<bool>>> + Send + 'a>>;

/// What [`Module::page_section`] and other data hooks return: `Box::pin(async move { … })`.
pub type SectionFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<Value>>> + Send + 'a>>;

/// A problem a module finds in its configuration, such as `Check::error("REVIEWS_API_KEY is empty")`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub level: Level,
    pub message: String,
}

impl Check {
    /// Works, but not as it should in production.
    pub fn warning(message: impl Into<String>) -> Self {
        Self {
            level: Level::Warning,
            message: message.into(),
        }
    }

    /// Doesn't work: `doctor` fails until it's fixed.
    pub fn error(message: impl Into<String>) -> Self {
        Self {
            level: Level::Error,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Level {
    Note,
    Warning,
    Error,
}

/// A check labelled with the module that reported it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ModuleCheck {
    pub module: &'static str,
    pub level: Level,
    pub message: String,
}

impl std::fmt::Display for ModuleCheck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.module, self.message)
    }
}

/// What the enabled modules' [`Module::content_checks`] find in a page or entry.
pub fn content_problems(content: &Content, config: &Config) -> Vec<Problem> {
    installed()
        .iter()
        .filter(|module| module.enabled(config))
        .flat_map(|module| module.content_checks(content))
        .collect()
}

/// Every installed module's checks; a switched-off module gets one note instead.
pub fn checks(config: &Config) -> Vec<ModuleCheck> {
    checks_of(installed(), config)
}

fn checks_of(modules: &[&dyn Module], config: &Config) -> Vec<ModuleCheck> {
    let mut found = Vec::new();
    for module in modules {
        if !module.enabled(config) {
            found.push(ModuleCheck {
                module: module.name(),
                level: Level::Note,
                message: "installed but switched off".to_owned(),
            });
            continue;
        }
        found.extend(module.checks(config).into_iter().map(|check| ModuleCheck {
            module: module.name(),
            level: check.level,
            message: check.message,
        }));
    }
    found
}

/// The module block whose fence is named `kind`, if an installed module adds one.
pub fn block(kind: &str) -> Option<&'static Block> {
    declared_blocks()
        .iter()
        .find(|(_, block)| block.kind == kind)
        .map(|(_, block)| block)
}

/// The classes module blocks may keep, per element, for the sanitizer.
pub fn block_classes() -> &'static [(&'static str, Vec<&'static str>)] {
    static CLASSES: OnceLock<Vec<(&'static str, Vec<&'static str>)>> = OnceLock::new();
    CLASSES.get_or_init(|| {
        let mut classes: Vec<(&'static str, Vec<&'static str>)> = Vec::new();
        for (module, block) in declared_blocks() {
            for &(element, names) in block.classes {
                let prefix = format!("{module}-");
                let names = names.iter().copied().filter(|name| {
                    let valid = name.starts_with(&prefix);
                    if !valid {
                        tracing::warn!(
                            module,
                            class = name,
                            "a module block class must start with `<module>-`; ignored"
                        );
                    }
                    valid
                });
                match classes.iter_mut().find(|(name, _)| *name == element) {
                    Some((_, list)) => list.extend(names),
                    None => classes.push((element, names.collect())),
                }
            }
        }
        classes
    })
}

fn declared_blocks() -> &'static [(&'static str, Block)] {
    static BLOCKS: OnceLock<Vec<(&'static str, Block)>> = OnceLock::new();
    BLOCKS.get_or_init(|| collect_blocks(installed()))
}

fn collect_blocks(modules: &[&dyn Module]) -> Vec<(&'static str, Block)> {
    let mut declared: Vec<(&'static str, Block)> = Vec::new();
    for module in modules {
        for block in module.blocks() {
            let valid = !block.kind.is_empty()
                && block
                    .kind
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
                && !crate::support::blocks::KINDS.contains(&block.kind)
                && !declared.iter().any(|(_, other)| other.kind == block.kind);
            if valid {
                declared.push((module.name(), *block));
            } else {
                tracing::warn!(
                    module = module.name(),
                    kind = block.kind,
                    "a module block needs a lowercase kind no other block uses; ignored"
                );
            }
        }
    }
    declared
}

/// A permission an installed module adds.
#[derive(Debug, Clone, Copy)]
pub struct ModulePermission {
    pub module: &'static str,
    pub permission: Permission,
    pub label: &'static str,
}

/// Every installed module's permissions, in module order; the badly named ones left out.
pub fn permissions() -> &'static [ModulePermission] {
    static PERMISSIONS: OnceLock<Vec<ModulePermission>> = OnceLock::new();
    PERMISSIONS.get_or_init(|| declared_permissions(installed()))
}

/// The module permission keyed `key`, if an installed module declares it.
pub fn permission(key: &str) -> Option<&'static ModulePermission> {
    permissions().iter().find(|declared| declared.permission.key() == key)
}

/// The permissions switched-on modules add while running (`Module::permissions_now`), without
/// those whose keys the core or a module's declared permissions already use.
pub fn permissions_now() -> Vec<ModulePermission> {
    let mut found: Vec<ModulePermission> = Vec::new();
    for module in running() {
        for (permission, label) in module.permissions_now() {
            let key = permission.key();
            let taken = Permission::CORE.iter().any(|core| core.key() == key)
                || self::permission(key).is_some()
                || found.iter().any(|other| other.permission.key() == key);
            if matches!(permission, Permission::Module(_)) && !taken {
                found.push(ModulePermission {
                    module: module.name(),
                    permission,
                    label,
                });
            }
        }
    }
    found
}

/// The switched-on modules, or none outside an application (Markdown rendered in a unit test).
fn running() -> Vec<&'static dyn Module> {
    match laravel::context::Context::current() {
        Some(_) => enabled(&laravel::config()),
        None => Vec::new(),
    }
}

/// A permission a switched-on module adds while running, by its key.
pub fn permission_now(key: &str) -> Option<ModulePermission> {
    permissions_now()
        .into_iter()
        .find(|declared| declared.permission.key() == key)
}

/// The HTML of a block a switched-on module knows while running (`Module::block_now`).
pub fn block_now(kind: &str, source: &str) -> Option<String> {
    running().into_iter().find_map(|module| module.block_now(kind, source))
}

/// The kinds of every installed module's [`Module::blocks`].
pub fn block_kinds() -> impl Iterator<Item = &'static str> {
    declared_blocks().iter().map(|(_, block)| block.kind)
}

/// The blocks switched-on modules describe while running (`Module::block_types_now`).
pub fn block_types_now() -> Vec<BlockType> {
    running()
        .into_iter()
        .flat_map(|module| module.block_types_now())
        .collect()
}

/// Whether a switched-on module has a block named `kind` while running (`Module::is_block_now`).
pub fn is_block_now(kind: &str) -> bool {
    running().into_iter().any(|module| module.is_block_now(kind))
}

/// A string a switched-on module translates while running (`Module::translate_now`).
pub fn translate_now(locale: &str, text: &str) -> Option<String> {
    running()
        .into_iter()
        .find_map(|module| module.translate_now(locale, text))
}

/// Strings switched-on modules translate while running (`Module::translations_now`).
pub fn translations_now(locale: &str, bundle: Bundle) -> Vec<(String, String)> {
    running()
        .into_iter()
        .flat_map(|module| module.translations_now(locale, bundle))
        .collect()
}

fn declared_permissions(modules: &[&dyn Module]) -> Vec<ModulePermission> {
    let mut declared: Vec<ModulePermission> = Vec::new();
    for module in modules {
        for &(permission, label) in module.permissions() {
            let valid = matches!(permission, Permission::Module(key) if is_module_key(module.name(), key))
                && !declared.iter().any(|other| other.permission == permission);
            if valid {
                declared.push(ModulePermission {
                    module: module.name(),
                    permission,
                    label,
                });
            } else {
                tracing::warn!(
                    module = module.name(),
                    permission = permission.key(),
                    "a module permission must be a Permission::Module named `<module>.<what>`, once; ignored"
                );
            }
        }
    }
    declared
}

/// `reviews.manage` for the module `reviews`: its name, a dot, then lowercase letters, digits, `_`.
fn is_module_key(module: &str, key: &str) -> bool {
    key.strip_prefix(module)
        .and_then(|rest| rest.strip_prefix('.'))
        .is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
}

/// A module's name for people, in the viewer's language: `site_search` → `Site search`, translated
/// like any server string (so a module can name itself in its `lang/<locale>/server.json`).
pub fn title(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut chars = words.chars();
    let title: String = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    crate::support::i18n::trans(&title)
}

/// The installed module called `name`, if it has settings.
pub fn with_settings(name: &str) -> Option<&'static dyn Module> {
    installed()
        .iter()
        .copied()
        .find(|module| module.name() == name && !module.settings().is_empty())
}

/// The installed modules with settings, for the links on Admin → Settings.
pub fn all_with_settings() -> Vec<&'static dyn Module> {
    installed()
        .iter()
        .copied()
        .filter(|module| !module.settings().is_empty())
        .collect()
}

/// Origins for the policy's `img-src`, `connect-src`, `font-src` and `frame-src`. Scripts need no
/// entry: they are trusted by nonce and `'strict-dynamic'` wherever they come from.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Csp {
    pub img: Vec<String>,
    pub connect: Vec<String>,
    pub font: Vec<String>,
    pub frame: Vec<String>,
}

impl Csp {
    pub fn extend(&mut self, other: Csp) {
        self.img.extend(other.img);
        self.connect.extend(other.connect);
        self.font.extend(other.font);
        self.frame.extend(other.frame);
    }

    fn keep_https_origins(&mut self, module: &str) {
        for list in [&mut self.img, &mut self.connect, &mut self.font, &mut self.frame] {
            list.retain(|origin| {
                let valid = is_https_origin(origin);
                if !valid {
                    tracing::warn!(module, origin, "a module asked the content security policy for something other than an https:// origin; ignored");
                }
                valid
            });
            list.sort();
            list.dedup();
        }
    }
}

/// Every installed module, in `cms.modules.json` order.
pub fn installed() -> &'static [&'static dyn Module] {
    registry().modules
}

/// Whether the module called `name` is compiled in.
pub fn is_installed(name: &str) -> bool {
    installed().iter().any(|module| module.name() == name)
}

/// The data of an overview card (see [`Module::dashboard`]).
pub type Card = std::pin::Pin<Box<dyn std::future::Future<Output = laravel::Result<Option<Value>>> + Send>>;

/// Every switched-on module's overview card for `user`, by module name.
pub async fn dashboard_cards(user: &User) -> laravel::Result<Map<String, Value>> {
    let mut cards = Map::new();
    for module in enabled(&laravel::config()) {
        if let Some(card) = module.dashboard(user)
            && let Some(data) = card.await?
        {
            cards.insert(module.name().to_owned(), data);
        }
    }
    Ok(cards)
}

/// Every switched-on module's editor panel for `page`, by module name.
pub async fn editor_panels(page: &crate::models::Page, user: &User) -> laravel::Result<Map<String, Value>> {
    let mut panels = Map::new();
    for module in enabled(&laravel::config()) {
        if let Some(data) = module.editor_panel(page, user).await? {
            panels.insert(module.name().to_owned(), data);
        }
    }
    Ok(panels)
}

/// What every installed module keeps about `user`, by module name, for their data export.
pub async fn personal_data(user: &User) -> laravel::Result<Map<String, Value>> {
    let mut data = Map::new();
    for module in installed() {
        if let Some(kept) = module.personal_data(user).await? {
            data.insert(module.name().to_owned(), kept);
        }
    }
    Ok(data)
}

/// Has every switched-on module add to the head of the home page or a live page (`Module::describe_page`).
pub async fn describe_page(page: Option<&LocalizedPage>, trail: &[Crumb]) -> laravel::Result<()> {
    for module in running() {
        module.describe_page(page, trail).await?;
    }
    Ok(())
}

/// The share image a switched-on module draws for `page`, or for the site with `None`.
pub fn share_image(page: Option<&LocalizedPage>) -> Option<String> {
    enabled(&laravel::config())
        .into_iter()
        .find_map(|module| module.share_image(page))
}

/// The switched-on modules' account choices for `user` (`None` on the sign-up form), keyed
/// `<module>.<key>`, with their labels in the current language.
pub async fn account_choices(user: Option<&User>) -> laravel::Result<Vec<Value>> {
    let mut choices = Vec::new();
    for module in enabled(&laravel::config()) {
        for choice in module.account_choices(user).await? {
            choices.push(serde_json::json!({
                "key": format!("{}.{}", module.name(), choice.key),
                "label": crate::support::i18n::trans(choice.label),
                "on": choice.on,
            }));
        }
    }
    Ok(choices)
}

/// Sets each account choice offered to `user` on when `on` names it (`<module>.<key>`), and off
/// otherwise; with `only_on`, as on the sign-up form, those not named are left alone.
pub async fn set_account_choices(user: &User, on: &[String], only_on: bool) -> laravel::Result<()> {
    for module in enabled(&laravel::config()) {
        for choice in module.account_choices(Some(user)).await? {
            let chosen = on.contains(&format!("{}.{}", module.name(), choice.key));
            if chosen != choice.on && (chosen || !only_on) {
                module.set_account_choice(user, choice.key, chosen).await?;
            }
        }
    }
    Ok(())
}

/// Whether a switched-on module gives `user` a way in that proves two factors (`Module::key_sign_in`).
pub async fn key_sign_in(user: &User) -> laravel::Result<bool> {
    for module in running() {
        if module.key_sign_in(user).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Has every installed module remove the ways to sign in it keeps for `user` (`User::reclaim`).
pub async fn reclaim(user: &User) -> laravel::Result<()> {
    for module in installed() {
        module.reclaim(user).await?;
    }
    Ok(())
}

/// Has every installed module fill its tables with showcase data.
pub async fn showcase() -> laravel::Result<()> {
    for module in installed() {
        module.showcase().await?;
    }
    Ok(())
}

/// Has every installed module delete what it keeps about `user`.
pub async fn forget(user: &User) -> laravel::Result<()> {
    for module in installed() {
        module.forget(user).await?;
    }
    Ok(())
}

/// Where browsers report policy violations, if a switched-on module takes them.
pub fn csp_reports(config: &Config) -> Option<&'static str> {
    enabled(config).into_iter().find_map(|module| module.csp_reports())
}

/// The installed modules that are switched on in `config`.
pub fn enabled(config: &Config) -> Vec<&'static dyn Module> {
    installed()
        .iter()
        .copied()
        .filter(|module| module.enabled(config))
        .collect()
}

/// The switched-on modules' sections under `page`, keyed by module name.
pub async fn page_sections(page: &crate::models::Page) -> laravel::Result<Map<String, Value>> {
    let config = laravel::config();
    let mut sections = Map::new();
    for module in enabled(&config) {
        if let Some(data) = module.page_section(page).await? {
            sections.insert(module.name().to_owned(), data);
        }
    }
    Ok(sections)
}

pub fn routes(route: &mut Router, role: AppRole, modules: &[&'static dyn Module]) {
    for module in modules {
        module.routes(route, role);
    }
}

pub fn channels(channels: &mut Channels, modules: &[&'static dyn Module]) {
    for module in modules {
        module.channels(channels);
    }
}

/// The `modules` shared prop: each module's props under its name.
pub async fn props(bundle: Bundle, locale: &str) -> laravel::Result<Map<String, Value>> {
    let mut props: Map<String, Value> = installed()
        .iter()
        .filter_map(|module| Some((module.name().to_owned(), module.props(bundle)?)))
        .collect();
    for module in enabled(&laravel::config()) {
        let Some(value) = module.shared_props(bundle, locale).await? else {
            continue;
        };
        match (props.get_mut(module.name()), value) {
            (Some(Value::Object(existing)), Value::Object(more)) => existing.extend(more),
            (_, value) => {
                props.insert(module.name().to_owned(), value);
            }
        }
    }
    Ok(props)
}

/// The switched-on modules' origins for `bundle`, checked and de-duplicated.
pub fn csp(bundle: Bundle) -> Csp {
    let mut merged = Csp::default();
    for module in enabled(&laravel::config()) {
        let mut csp = module.csp(bundle);
        csp.keep_https_origins(module.name());
        merged.extend(csp);
    }
    merged.keep_https_origins("all");
    merged
}

/// The switched-on modules' origins read for this request (`Module::csp_now`), checked.
pub async fn csp_now(bundle: Bundle) -> Csp {
    let mut merged = Csp::default();
    for module in enabled(&laravel::config()) {
        let mut csp = module.csp_now(bundle).await;
        csp.keep_https_origins(module.name());
        merged.extend(csp);
    }
    merged
}

/// The switched-on modules' `<head>` tags, by bundle (`site`, `admin`), for the root views.
pub fn head(config: &Config) -> Value {
    let tags = |bundle: Bundle| -> String { enabled(config).iter().map(|module| module.head(bundle)).collect() };
    serde_json::json!({ "site": tags(Bundle::Site), "admin": tags(Bundle::Admin) })
}

/// The Vite entry of each module page, by bundle (`site`, `admin`) and component name, so the root
/// views can preload it like a core page.
pub fn pages() -> Value {
    let mut bundles = Map::new();
    for (bundle, component, entry) in registry().pages {
        bundles
            .entry(*bundle)
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
            .expect("an object")
            .insert((*component).to_owned(), Value::String((*entry).to_owned()));
    }
    for bundle in ["site", "admin"] {
        bundles.entry(bundle).or_insert_with(|| Value::Object(Map::new()));
    }
    Value::Object(bundles)
}

/// `https://host` or `https://host:port`, where the host may start with one `*.` label for its
/// subdomains but must name at least a domain under a public suffix (`*.example.com`, never `*`,
/// `*.com`, `*.co.uk`, `*.github.io` or `https://*:*`). Without the whole public suffix list,
/// wildcards are refused under a country's second-level registries and the common shared hosts,
/// where every subdomain is someone else's site.
pub fn is_https_origin(origin: &str) -> bool {
    let Some(rest) = origin.strip_prefix("https://") else {
        return false;
    };
    let (host, port) = match rest.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (rest, None),
    };
    if port.is_some_and(|port| port.is_empty() || port.len() > 5 || !port.chars().all(|c| c.is_ascii_digit())) {
        return false;
    }
    let (wildcard, name) = match host.strip_prefix("*.") {
        Some(name) => (true, name),
        None => (false, host),
    };
    let labels: Vec<&str> = name.split('.').collect();
    let label_ok = |label: &&str| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    };
    labels.iter().all(label_ok)
        && labels.len() >= if wildcard { 2 } else { 1 }
        && !(wildcard && is_shared_suffix(&name.to_ascii_lowercase()))
}

/// Shared hosting domains, each subdomain of which is anyone's site.
const SHARED_HOSTS: [&str; 18] = [
    "github.io",
    "gitlab.io",
    "herokuapp.com",
    "vercel.app",
    "netlify.app",
    "pages.dev",
    "workers.dev",
    "web.app",
    "firebaseapp.com",
    "appspot.com",
    "blogspot.com",
    "cloudfront.net",
    "azurewebsites.net",
    "amazonaws.com",
    "onrender.com",
    "up.railway.app",
    "fly.dev",
    "glitch.me",
];

/// Whether `name` is (or ends in) a suffix under which anyone may register: a country's
/// second-level registry such as `co.uk` or `com.au`, or a shared host.
fn is_shared_suffix(name: &str) -> bool {
    if SHARED_HOSTS
        .iter()
        .any(|host| name == *host || name.ends_with(&format!(".{host}")))
    {
        return true;
    }
    match name.split('.').collect::<Vec<_>>()[..] {
        [second, country] if country.len() == 2 => matches!(
            second,
            "co" | "com"
                | "net"
                | "org"
                | "gov"
                | "edu"
                | "ac"
                | "or"
                | "ne"
                | "go"
                | "gob"
                | "nic"
                | "ltd"
                | "plc"
                | "sch"
                | "me"
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_1_only_https_origins_reach_the_policy() {
        let mut csp = Csp {
            img: vec![
                "https://cdn.example.com".into(),
                "https://cdn.example.com".into(),
                "http://plain.example.com".into(),
                "https://evil.example.com; script-src *".into(),
                "'unsafe-inline'".into(),
                "*".into(),
                "https://*".into(),
                "https://*:*".into(),
                "https://*.com".into(),
                "https://*.co.uk".into(),
                "https://*.github.io".into(),
                "https://a.*.example.com".into(),
                "https://cdn.example.com:".into(),
            ],
            connect: vec!["https://api.example.com:8443".into(), "https://*.example.com".into()],
            ..Csp::default()
        };
        csp.keep_https_origins("test");

        assert_eq!(csp.img, ["https://cdn.example.com"]);
        assert_eq!(csp.connect, ["https://*.example.com", "https://api.example.com:8443"]);
    }

    struct Reviews;

    impl Module for Reviews {
        fn name(&self) -> &'static str {
            "reviews"
        }

        fn permissions(&self) -> &'static [(Permission, &'static str)] {
            &[
                (Permission::Module("reviews.manage"), "Manage reviews"),
                (Permission::Module("reviews.manage"), "Twice"),
                (Permission::Module("pages.delete"), "Someone else's prefix"),
                (Permission::Module("reviewsx.manage"), "Not a dot"),
                (Permission::Module("reviews.Manage"), "Not lowercase"),
                (Permission::PagesDelete, "A core permission"),
            ]
        }
    }

    struct Blocks;

    impl Module for Blocks {
        fn name(&self) -> &'static str {
            "blocks"
        }

        fn blocks(&self) -> &'static [Block] {
            fn render(_: &str) -> String {
                String::new()
            }
            &[
                Block {
                    kind: "quote",
                    render,
                    classes: &[],
                },
                Block {
                    kind: "quote",
                    render,
                    classes: &[],
                },
                Block {
                    kind: "hero",
                    render,
                    classes: &[],
                },
                Block {
                    kind: "Bad kind",
                    render,
                    classes: &[],
                },
            ]
        }
    }

    #[test]
    fn module_4_block_kinds_are_unique_and_never_the_cores() {
        let declared = collect_blocks(&[&Blocks]);

        assert_eq!(declared.len(), 1);
        assert_eq!(declared[0].1.kind, "quote");
    }

    #[test]
    fn module_2_a_module_adds_only_permissions_named_for_it() {
        let declared = declared_permissions(&[&Reviews]);

        assert_eq!(declared.len(), 1);
        assert_eq!(declared[0].permission.key(), "reviews.manage");
        assert_eq!(declared[0].module, "reviews");
    }

    struct Broken(bool);

    impl Module for Broken {
        fn name(&self) -> &'static str {
            "broken"
        }

        fn enabled(&self, _config: &Config) -> bool {
            self.0
        }

        fn checks(&self, _config: &Config) -> Vec<Check> {
            vec![
                Check::error("BROKEN_API_KEY is empty"),
                Check::warning("needs a queue worker"),
            ]
        }
    }

    #[test]
    fn module_3_checks_are_labelled_and_skipped_while_off() {
        let config = Config::default();

        let on = checks_of(&[&Broken(true)], &config);
        assert_eq!(on.len(), 2);
        assert_eq!((on[0].module, on[0].level), ("broken", Level::Error));
        assert_eq!(on[0].to_string(), "broken: BROKEN_API_KEY is empty");

        let off = checks_of(&[&Broken(false)], &config);
        assert_eq!(off.len(), 1);
        assert_eq!(off[0].level, Level::Note);
    }
}
