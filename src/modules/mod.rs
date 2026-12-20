//! Modules: optional features that live in `modules/<name>/` and switch on with one line in
//! `cms.modules.json` (`npm run module:add <name>`). See docs/modules.md.
//!
//! A module is a crate (`cms-module-<name>`) that uses the kernel as `cms_kernel::…`; the site
//! (`app/`) installs the modules it lists with [`install`]. Each hands the kernel a [`Module`], and
//! the kernel asks every installed module for its routes, broadcast channels, web middleware, shared
//! props, the origins its pages need in the content security policy and where violations are
//! reported, the permissions it adds to the roles editor and the settings staff edit under Admin →
//! Settings. Hooks that only one part of the site asks for are extension traits the module registers
//! in [`Module::extend`] (see [`Extensions`]): the kernel's own for accounts, email, texts, the admin
//! overview and seeding ([`AccountHooks`] and the others), and the pages module's `PageHooks` for
//! what it adds to pages (blocks, page fields, sections, checks, content types). Anything else
//! (events, commands, schedules, config sections, ts-rs types) is discovered like the kernel's own.
//! The frontend half (pages, admin navigation, translations) is wired up by
//! resources/js/vite/modules.ts from the same list.

pub mod exports;
mod extensions;
mod hooks;
pub mod profile_sections;
pub mod public_pages;
pub mod reportable;
pub mod settings;

use std::sync::OnceLock;

use laravel::broadcast::Channels;
use laravel::config::Config;
use laravel::http::MiddlewareGroup;
use laravel::prelude::*;
use serde_json::{Map, Value};

use crate::config::cms::AppRole;
use crate::models::{Permission, User};
use crate::support::i18n::Bundle;

pub use crate::support::html::escape;
pub use extensions::{Extensions, hooks};
pub use hooks::{AccountHooks, DashboardHooks, MailHooks, SeedHooks, TextHooks};
pub use profile_sections::{ProfileItem, ProfileSection, ProfileSectionFuture};
pub use public_pages::{PublicPage, PublicPagesFuture};
pub use reportable::{ReportAction, ReportKind, Reportable, Subject, SubjectFuture};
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
    extensions::register(installed());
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
/// The deprecated methods moved to the kernel's extension traits ([`AccountHooks`], [`MailHooks`],
/// [`TextHooks`], [`DashboardHooks`], [`SeedHooks`]) and go in 3.0.
pub trait Module: Sync {
    /// The module's folder name, also the key of its shared props.
    fn name(&self) -> &'static str;

    /// Adds to each application's configuration when it's built (whether the module is on or
    /// not), such as state the module keeps per application with `config.set`, read back with
    /// `laravel::config().get::<T>()`. Tests build many applications in one process, so state
    /// kept here stays apart where a `static` would be shared.
    fn configure(&self, _config: &mut Config) {}

    /// Registers the module's hooks into other modules, such as its blocks and page fields:
    /// `extensions.add::<dyn PageHooks>(self)` for the pages module's `PageHooks`. Asked
    /// once, when the modules are installed; see [`Extensions`].
    fn extend(&'static self, _extensions: &mut Extensions) {}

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

    /// Shared props for the signed-in `user`, such as what they may open: merged into
    /// `modules.<name>` like [`shared_props`](Self::shared_props), and only asked while someone is
    /// signed in and the module is on.
    fn props_for<'a>(&'a self, _bundle: Bundle, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Middleware for every web request, run right after the site is resolved, so it wraps the
    /// account check, imported redirects, the locale, Inertia and the handler (src/app.rs).
    /// Installed modules add theirs whether they're on or not, so each middleware checks for itself.
    fn web_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new()
    }

    /// Middleware around each page as it's sent: after the locale is set, around Inertia's rendering,
    /// so it sees the finished HTML or JSON (src/app.rs). Like [`Module::web_middleware`], added
    /// whether the module is on or not.
    fn page_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new()
    }

    /// Tables it writes while serving visitors, such as counts and logs, that no page shows: the
    /// response cache doesn't take a write to one as a change of what pages show. Leave out any
    /// table whose rows a page shows, or cached pages keep showing the old rows.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &[]
    }

    /// Patterns of its public routes (`/blog/{*path}`) whose pages change only when stored data does,
    /// which the response cache offers to cache.
    fn cacheable_routes(&self) -> Vec<String> {
        Vec::new()
    }

    /// What makes this visitor's pages differ from another guest's, such as the feature flags they
    /// see, as a short string; the response cache keeps a copy per variant. `None` when nothing does.
    fn page_variant(&self) -> VariantFuture<'_> {
        Box::pin(async { Ok(None) })
    }

    /// The pages it serves to visitors on the current site, such as `/contact` or each live page
    /// ([`public_pages`]). Other modules gather them, such as the sitemap module, so describe the
    /// pages and leave the rest to them. Leave out pages that need signing in, pages their authors
    /// asked to keep out of lists, and addresses that only answer forms or scripts. Asked while the
    /// module runs.
    fn public_pages(&self) -> PublicPagesFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// What members may report of its content, such as comments, and what staff may do about a
    /// report ([`reportable`]). Other modules take the reports, such as the reports module, so it
    /// needn't know about them. Asked while the module runs.
    fn reportable(&self) -> Option<&'static dyn Reportable> {
        None
    }

    /// What it adds to `user`'s public profile, such as their latest comments, as a titled list of
    /// links ([`profile_sections`]); `None` for nothing. The profiles module shows it under the
    /// module's name, so it needn't know about it. Only what anyone may see on the site belongs
    /// here. Asked while the module runs, for each profile shown.
    fn profile_section<'a>(&'a self, user: &'a User) -> ProfileSectionFuture<'a> {
        let _ = user;
        Box::pin(async { Ok(None) })
    }

    /// Lists staff can download as CSV or Excel through the exports module, such as the contact
    /// module's inbox. Asked while the module is on; see [`exports::Export`].
    fn exports(&self) -> &'static [exports::Export] {
        &[]
    }

    /// Cookies the module's own script on the site sets and its server code reads, such as the
    /// consent module's `cms_consent`: left unencrypted, since the browser writes them. Their
    /// values are whatever the browser sent, so check them like any input.
    fn plain_cookies(&self) -> &'static [&'static str] {
        &[]
    }

    /// Called for each failure the app reports (server errors, failed jobs and tasks), after it's
    /// logged, as `report_all` reporters are (src/app.rs). It must return at once: spawn any work
    /// (`laravel::task::spawn`). Installed modules get it whether they're on or not.
    fn report(&self, _error: &laravel::Error) {}

    /// Moved to [`DashboardHooks::dashboard`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `DashboardHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `DashboardHooks::dashboard` and register `DashboardHooks` in `Module::extend`"
    )]
    fn dashboard(&self, _user: &User) -> Option<Card> {
        None
    }

    /// Moved to [`DashboardHooks::overview_tiles`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `DashboardHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `DashboardHooks::overview_tiles` and register `DashboardHooks` in `Module::extend`"
    )]
    fn overview_tiles<'a>(&'a self, _user: &'a User) -> TilesFuture<'a> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Moved to [`DashboardHooks::activity_link`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `DashboardHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `DashboardHooks::activity_link` and register `DashboardHooks` in `Module::extend`"
    )]
    fn activity_link<'a>(&'a self, _subject_type: &'a str, _id: u64, _user: &'a User) -> LinkFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// What the module adds to the AI assistants' site overview (`site_overview` tool): an
    /// object whose keys join the overview's own, such as the pages module's `content_types`.
    /// Check the person's permissions here.
    fn site_overview<'a>(&'a self, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// The site's share image (`og:image`) the module draws, as a path or URL, for pages with no
    /// image of their own and the site's other pages (the og_images module's card). The first
    /// switched-on module that answers wins.
    fn share_image(&self) -> Option<String> {
        None
    }

    /// Moved to [`AccountHooks::personal_data`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `AccountHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `AccountHooks::personal_data` and register `AccountHooks` in `Module::extend`"
    )]
    fn personal_data<'a>(&'a self, _user: &'a User) -> SectionFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Moved to [`AccountHooks::forget`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `AccountHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `AccountHooks::forget` and register `AccountHooks` in `Module::extend`"
    )]
    fn forget<'a>(&'a self, _user: &'a User) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Moved to [`SeedHooks::showcase`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `SeedHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `SeedHooks::showcase` and register `SeedHooks` in `Module::extend`"
    )]
    fn showcase(&self) -> Task<'_> {
        Box::pin(async { Ok(()) })
    }

    /// Moved to [`SeedHooks::seed`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `SeedHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `SeedHooks::seed` and register `SeedHooks` in `Module::extend`"
    )]
    fn seed(&self) -> Task<'_> {
        Box::pin(async { Ok(()) })
    }

    /// Moved to [`SeedHooks::demo`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `SeedHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `SeedHooks::demo` and register `SeedHooks` in `Module::extend`"
    )]
    fn demo(&self) -> Task<'_> {
        Box::pin(async { Ok(()) })
    }

    /// Moved to [`AccountHooks::reclaim`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `AccountHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `AccountHooks::reclaim` and register `AccountHooks` in `Module::extend`"
    )]
    fn reclaim<'a>(&'a self, _user: &'a User) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Moved to [`AccountHooks::key_sign_in`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `AccountHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `AccountHooks::key_sign_in` and register `AccountHooks` in `Module::extend`"
    )]
    fn key_sign_in<'a>(&'a self, _user: &'a User) -> FlagFuture<'a> {
        Box::pin(async { Ok(false) })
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

    /// Other names the module's permission keys may start with, besides its own, for keys it took
    /// over from the core and kept so roles keep their grants: the pages module's `posts`,
    /// `content_model` and `globals`. One that's another installed module's name is ignored.
    fn permission_prefixes(&self) -> &'static [&'static str] {
        &[]
    }

    /// Permissions known only while the application runs, such as those of plugins switched on
    /// for the current site, each with its label. A key the core or a module already uses is left
    /// out. Asked whenever permissions are listed or checked, so answer from memory.
    fn permissions_now(&self) -> Vec<(Permission, &'static str)> {
        Vec::new()
    }

    /// How the roles editor shows one of the module's `permissions_now`, when its label needs more
    /// than translating as it is: the label in the current language and the heading it goes
    /// under. The pages module names each content type's permissions this way.
    fn permission_text(&self, _key: &str) -> Option<(String, String)> {
        None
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

    /// Configuration problems, reported like the core's own: logged at startup, listed by `doctor`
    /// and on Admin → System. An error makes `doctor` fail. Only asked while the module is on.
    fn checks(&self, _config: &Config) -> Vec<Check> {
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

    /// Route parameters naming rows of this module's per-site tables. A request on one site naming
    /// another site's row is answered 404 before any handler runs (docs/multi-site.md).
    fn site_scoped(&self) -> &'static [crate::support::sites::Scoped] {
        &[]
    }

    /// Moved to [`AccountHooks::account_choices`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `AccountHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `AccountHooks::account_choices` and register `AccountHooks` in `Module::extend`"
    )]
    fn account_choices<'a>(&'a self, _user: Option<&'a User>) -> ChoicesFuture<'a> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Moved to [`AccountHooks::set_account_choice`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `AccountHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `AccountHooks::set_account_choice` and register `AccountHooks` in `Module::extend`"
    )]
    fn set_account_choice<'a>(&'a self, _user: &'a User, _key: &'a str, _on: bool) -> Task<'a> {
        Box::pin(async { Ok(()) })
    }

    /// Moved to [`MailHooks::restyle_mail`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `MailHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `MailHooks::restyle_mail` and register `MailHooks` in `Module::extend`"
    )]
    fn restyle_mail<'a>(&'a self, _mail: &'a crate::support::core_mail::CoreMail) -> RestyleFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Moved to [`MailHooks::mail_templates`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `MailHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `MailHooks::mail_templates` and register `MailHooks` in `Module::extend`"
    )]
    fn mail_templates(&self) -> TemplatesFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Moved to [`MailHooks::mail_audiences`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `MailHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `MailHooks::mail_audiences` and register `MailHooks` in `Module::extend`"
    )]
    fn mail_audiences(&self) -> AudiencesFuture<'_> {
        Box::pin(async { Ok(Vec::new()) })
    }

    /// Moved to [`MailHooks::send_template`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `MailHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `MailHooks::send_template` and register `MailHooks` in `Module::extend`"
    )]
    fn send_template<'a>(&'a self, _mail: &'a crate::support::template_mail::TemplateMail) -> SendFuture<'a> {
        Box::pin(async { Ok(None) })
    }

    /// Moved to [`TextHooks::sends_texts`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `TextHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `TextHooks::sends_texts` and register `TextHooks` in `Module::extend`"
    )]
    fn sends_texts(&self) -> bool {
        false
    }

    /// Moved to [`TextHooks::send_text`]: implement it there and register the trait in
    /// [`extend`](Self::extend). Until 3.0, a module that doesn't register `TextHooks` is still
    /// asked through this method.
    #[deprecated(
        since = "2.6.0",
        note = "implement `TextHooks::send_text` and register `TextHooks` in `Module::extend`"
    )]
    fn send_text<'a>(&'a self, _text: &'a crate::support::texts::Text) -> TextFuture<'a> {
        Box::pin(async { Ok(None) })
    }
}

/// Tables no page shows, which the response cache doesn't count as a change: the framework's own
/// (sessions, the cache, queued jobs), the kernel's logs and each installed module's
/// [`Module::traffic_tables`].
pub fn traffic_tables() -> Vec<&'static str> {
    let mut tables = vec![
        "cache",
        "cache_locks",
        "sessions",
        "jobs",
        "job_batches",
        "job_batch_jobs",
        "failed_jobs",
        "migrations",
        "refreshed_database",
        "audit_logs",
    ];
    tables.extend(
        installed()
            .iter()
            .flat_map(|module| module.traffic_tables().iter().copied()),
    );

    tables
}

/// The public routes the enabled modules offer to cache ([`Module::cacheable_routes`]).
pub fn cacheable_routes() -> Vec<String> {
    enabled(&laravel::config())
        .into_iter()
        .flat_map(|module| module.cacheable_routes())
        .collect()
}

/// What sets this visitor's pages apart from another guest's, from every enabled module that says
/// ([`Module::page_variant`]); `None` when nothing does.
pub async fn page_variant() -> laravel::Result<Option<String>> {
    let mut variants = Vec::new();
    for module in enabled(&laravel::config()) {
        if let Some(variant) = module.page_variant().await? {
            variants.push(format!("{}={variant}", module.name()));
        }
    }

    Ok((!variants.is_empty()).then(|| variants.join(";")))
}

/// What [`Module::page_variant`] returns.
pub type VariantFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<String>>> + Send + 'a>>;

/// What [`TextHooks::send_text`] returns.
pub type TextFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<crate::support::texts::Outcome>>> + Send + 'a>>;

/// What [`MailHooks::mail_templates`] returns.
pub type TemplatesFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Vec<crate::support::template_mail::Template>>> + Send + 'a>>;

/// What [`MailHooks::mail_audiences`] returns.
pub type AudiencesFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Vec<crate::support::template_mail::Audience>>> + Send + 'a>>;

/// What [`MailHooks::send_template`] returns.
pub type SendFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<u64>>> + Send + 'a>>;

/// Something a module offers people about their account ([`AccountHooks::account_choices`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountChoice {
    /// Unique within the module.
    pub key: &'static str,
    /// In English; translated where it's shown.
    pub label: &'static str,
    pub on: bool,
}

/// What [`AccountHooks::account_choices`] returns.
pub type ChoicesFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Vec<AccountChoice>>> + Send + 'a>>;

/// What [`MailHooks::restyle_mail`] returns.
pub type RestyleFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<crate::support::core_mail::Restyled>>> + Send + 'a>>;

/// What [`AccountHooks::key_sign_in`] returns.
pub type FlagFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<bool>> + Send + 'a>>;

/// Work a hook does that yields nothing, such as [`AccountHooks::forget`].
pub type Task<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<()>> + Send + 'a>>;

/// What [`Module::notice_choice`] returns.
pub type ChoiceFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<bool>>> + Send + 'a>>;

/// What [`PageHooks::page_section`] and other data hooks return: `Box::pin(async move { … })`.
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
pub fn running() -> Vec<&'static dyn Module> {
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
            let valid = matches!(permission, Permission::Module(key) if owns_key(*module, modules, key))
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

/// Whether `key` is named for `module`: after its name, or after one of its
/// `permission_prefixes` that no other module among `modules` is named.
fn owns_key(module: &dyn Module, modules: &[&dyn Module], key: &str) -> bool {
    is_module_key(module.name(), key)
        || module
            .permission_prefixes()
            .iter()
            .any(|prefix| is_module_key(prefix, key) && !modules.iter().any(|other| other.name() == *prefix))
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

/// What [`DashboardHooks::overview_tiles`] returns.
pub type TilesFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Vec<Tile>>> + Send + 'a>>;

/// What [`DashboardHooks::activity_link`] returns.
pub type LinkFuture<'a> = std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<String>>> + Send + 'a>>;

/// A count at the top of the admin overview (see [`DashboardHooks::overview_tiles`]).
#[derive(Clone, Debug, serde::Serialize, ts_rs::TS)]
#[ts(export, rename = "OverviewTile")]
pub struct Tile {
    /// In English; the overview translates it.
    pub label: &'static str,
    pub value: u64,
    /// A Nuxt UI icon name, such as `i-lucide-file-text`.
    pub icon: &'static str,
    /// The list it opens, when the person may see it.
    pub to: Option<String>,
}

/// Every switched-on module's overview tiles for `user`, in install order.
pub async fn overview_tiles(user: &User) -> laravel::Result<Vec<Tile>> {
    let mut tiles = Vec::new();
    for (_, hooks) in hooks::<dyn DashboardHooks>(&enabled(&laravel::config())) {
        tiles.extend(hooks.overview_tiles(user).await?);
    }
    Ok(tiles)
}

/// Where a module's audit subject leads for `user` (see [`DashboardHooks::activity_link`]).
pub async fn activity_link(subject_type: &str, id: u64, user: &User) -> laravel::Result<Option<String>> {
    for (_, hooks) in hooks::<dyn DashboardHooks>(&enabled(&laravel::config())) {
        if let Some(link) = hooks.activity_link(subject_type, id, user).await? {
            return Ok(Some(link));
        }
    }
    Ok(None)
}

/// The data of an overview card (see [`DashboardHooks::dashboard`]).
pub type Card = std::pin::Pin<Box<dyn std::future::Future<Output = laravel::Result<Option<Value>>> + Send>>;

/// Every switched-on module's overview card for `user`, by module name.
pub async fn dashboard_cards(user: &User) -> laravel::Result<Map<String, Value>> {
    let mut cards = Map::new();
    for (name, hooks) in hooks::<dyn DashboardHooks>(&enabled(&laravel::config())) {
        if let Some(card) = hooks.dashboard(user)
            && let Some(data) = card.await?
        {
            cards.insert(name.to_owned(), data);
        }
    }
    Ok(cards)
}

/// What every installed module keeps about `user`, by module name, for their data export.
pub async fn personal_data(user: &User) -> laravel::Result<Map<String, Value>> {
    let mut data = Map::new();
    for (name, hooks) in hooks::<dyn AccountHooks>(installed()) {
        if let Some(kept) = hooks.personal_data(user).await? {
            data.insert(name.to_owned(), kept);
        }
    }
    Ok(data)
}

/// The switched-on modules' account choices for `user` (`None` on the sign-up form), keyed
/// `<module>.<key>`, with their labels in the current language.
pub async fn account_choices(user: Option<&User>) -> laravel::Result<Vec<Value>> {
    let mut choices = Vec::new();
    for (name, hooks) in hooks::<dyn AccountHooks>(&enabled(&laravel::config())) {
        for choice in hooks.account_choices(user).await? {
            choices.push(serde_json::json!({
                "key": format!("{name}.{}", choice.key),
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
    for (name, hooks) in hooks::<dyn AccountHooks>(&enabled(&laravel::config())) {
        for choice in hooks.account_choices(Some(user)).await? {
            let chosen = on.contains(&format!("{name}.{}", choice.key));
            if chosen != choice.on && (chosen || !only_on) {
                hooks.set_account_choice(user, choice.key, chosen).await?;
            }
        }
    }
    Ok(())
}

/// Whether a switched-on module gives `user` a way in that proves two factors (`AccountHooks::key_sign_in`).
pub async fn key_sign_in(user: &User) -> laravel::Result<bool> {
    for (_, hooks) in hooks::<dyn AccountHooks>(&running()) {
        if hooks.key_sign_in(user).await? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Has every installed module remove the ways to sign in it keeps for `user` (`User::reclaim`).
pub async fn reclaim(user: &User) -> laravel::Result<()> {
    for (_, hooks) in hooks::<dyn AccountHooks>(installed()) {
        hooks.reclaim(user).await?;
    }
    Ok(())
}

/// The site's share image a switched-on module draws (`Module::share_image`).
pub fn share_image() -> Option<String> {
    running().into_iter().find_map(|module| module.share_image())
}

/// Has every installed module add what it seeds by default (`SeedHooks::seed`).
pub async fn seed() -> laravel::Result<()> {
    for (_, hooks) in hooks::<dyn SeedHooks>(installed()) {
        hooks.seed().await?;
    }
    Ok(())
}

/// Has every installed module add its demo content (`SeedHooks::demo`). Refused in production, like
/// the demo seeder: demo accounts share one known password.
pub async fn demo() -> laravel::Result<()> {
    if laravel::config().app.env.is_production() {
        return Err(laravel::Error::msg("demo content never goes into production"));
    }
    for (_, hooks) in hooks::<dyn SeedHooks>(installed()) {
        hooks.demo().await?;
    }
    Ok(())
}

/// What switched-on modules add to the AI assistants' site overview (`Module::site_overview`),
/// merged into one object.
pub async fn site_overview(user: &User) -> laravel::Result<serde_json::Map<String, Value>> {
    let mut merged = serde_json::Map::new();
    for module in enabled(&laravel::config()) {
        if let Some(Value::Object(section)) = module.site_overview(user).await? {
            merged.extend(section);
        }
    }
    Ok(merged)
}

/// The label and heading a switched-on module gives one of its running permissions
/// (`Module::permission_text`).
pub fn permission_text(key: &str) -> Option<(String, String)> {
    running().into_iter().find_map(|module| module.permission_text(key))
}

/// Has every installed module fill its tables with showcase data.
pub async fn showcase() -> laravel::Result<()> {
    for (_, hooks) in hooks::<dyn SeedHooks>(installed()) {
        hooks.showcase().await?;
    }
    Ok(())
}

/// Has every installed module delete what it keeps about `user`.
pub async fn forget(user: &User) -> laravel::Result<()> {
    for (_, hooks) in hooks::<dyn AccountHooks>(installed()) {
        hooks.forget(user).await?;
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

thread_local! {
    static ROUTING: std::cell::RefCell<Vec<&'static dyn Module>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The switched-on modules, for a [`Module::routes`] or [`Module::api_routes`] that depends on
/// the others: routes are registered before the application starts, where `laravel::config()`
/// can't be read yet. Empty outside them.
pub fn routing() -> Vec<&'static dyn Module> {
    ROUTING.with(|modules| modules.borrow().clone())
}

pub fn routes(route: &mut Router, role: AppRole, modules: &[&'static dyn Module]) {
    while_routing(modules, || {
        for module in modules {
            module.routes(route, role);
        }
    });
}

/// Each module's [`Module::api_routes`], under `/api`.
pub fn api_routes(route: &mut Router, role: AppRole, modules: &[&'static dyn Module]) {
    while_routing(modules, || {
        for module in modules {
            module.api_routes(route, role);
        }
    });
}

fn while_routing(modules: &[&'static dyn Module], register: impl FnOnce()) {
    ROUTING.with(|routing| *routing.borrow_mut() = modules.to_vec());
    register();
    ROUTING.with(|routing| routing.borrow_mut().clear());
}

pub fn channels(channels: &mut Channels, modules: &[&'static dyn Module]) {
    for module in modules {
        module.channels(channels);
    }
}

/// The `modules` shared prop: each module's props under its name.
pub async fn props(bundle: Bundle, locale: &str, user: Option<&User>) -> laravel::Result<Map<String, Value>> {
    let mut props: Map<String, Value> = installed()
        .iter()
        .filter_map(|module| Some((module.name().to_owned(), module.props(bundle)?)))
        .collect();
    let mut merge = |name: &str, value: Value| match (props.get_mut(name), value) {
        (Some(Value::Object(existing)), Value::Object(more)) => existing.extend(more),
        (_, value) => {
            props.insert(name.to_owned(), value);
        }
    };
    for module in enabled(&laravel::config()) {
        if let Some(value) = module.shared_props(bundle, locale).await? {
            merge(module.name(), value);
        }
        if let Some(user) = user
            && let Some(value) = module.props_for(bundle, user).await?
        {
            merge(module.name(), value);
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
    fn module_6_routes_can_ask_which_modules_are_switched_on() {
        struct On;
        impl Module for On {
            fn name(&self) -> &'static str {
                "on"
            }
        }
        static ON: On = On;

        let mut asked = Vec::new();
        while_routing(&[&ON], || {
            asked = routing().iter().map(|module| module.name()).collect();
        });
        assert_eq!(asked, ["on"]);
        assert!(routing().is_empty(), "only while routes are registered");
    }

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
                (Permission::SettingsManage, "A core permission"),
            ]
        }
    }

    #[test]
    fn module_2_a_module_adds_only_permissions_named_for_it() {
        let declared = declared_permissions(&[&Reviews]);

        assert_eq!(declared.len(), 1);
        assert_eq!(declared[0].permission.key(), "reviews.manage");
        assert_eq!(declared[0].module, "reviews");
    }

    struct Shop;

    impl Module for Shop {
        fn name(&self) -> &'static str {
            "shop"
        }

        fn permissions(&self) -> &'static [(Permission, &'static str)] {
            &[
                (Permission::Module("shop.manage"), "Its own name"),
                (Permission::Module("orders.view"), "A prefix it took over"),
                (Permission::Module("reviews.reply"), "Another installed module's name"),
                (Permission::Module("refunds.issue"), "A prefix it didn't claim"),
            ]
        }

        fn permission_prefixes(&self) -> &'static [&'static str] {
            &["orders", "reviews"]
        }
    }

    #[test]
    fn module_5_a_module_may_keep_keys_under_prefixes_no_other_module_is_named() {
        let declared = declared_permissions(&[&Reviews, &Shop]);
        let keys: Vec<_> = declared.iter().map(|declared| declared.permission.key()).collect();

        assert_eq!(keys, ["reviews.manage", "shop.manage", "orders.view"]);
        assert!(declared[2].module == "shop");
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
