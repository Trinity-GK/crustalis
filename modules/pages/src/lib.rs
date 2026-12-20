//! Pages: the site's pages, posts, tags and content type addresses, and the admin's page and entry
//! editors, trash, content model and globals, with the models (`models`), what other modules add to
//! pages (`hooks::PageHooks`), and Markdown and blocks (`support::markdown`, `support::blocks`).
//! Removed with `npm run module:remove pages`, the site has no
//! pages and the admin no editors.

pub mod admin;
mod console;
pub mod events;
pub mod hooks;
mod listeners;
mod media_uses;
pub mod models;
mod overview;
pub mod permissions;
mod public_pages;
mod seeding;
pub mod site;
pub mod support;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::broadcast::{Channels, Member};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;

use crate::models::{Page, PagePolicy};
use crate::support::content_model;
use crate::support::content_types::{self, Action};
use crate::support::globals;
use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{
    AccountHooks, Card, DashboardHooks, Extensions, LinkFuture, Module, PublicPagesFuture, SectionFuture, SeedHooks,
    Task, TilesFuture, enabled, installed,
};
use cms_kernel::support::i18n::{self, Bundle};
use cms_kernel::support::sites::Scoped;
use cms_module_media::hooks::{MediaHooks, MediaUsesFuture};
use serde_json::json;

use site::{content_lists, home, page_translations, pages, posts, tags};

pub static MODULE: Pages = Pages;

pub struct Pages;

impl Module for Pages {
    fn name(&self) -> &'static str {
        "pages"
    }

    /// Editing locks, renewed while staff edit.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["page_locks"]
    }

    /// The site's country and time zone, for phone, address and opening-hours fields.
    fn settings(&self) -> &'static [cms_kernel::modules::Setting] {
        crate::support::local::SETTINGS
    }

    fn configure(&self, config: &mut laravel::config::Config) {
        // This app's copy of the content types defined in the admin.
        config.set(content_model::Registry::default());
    }

    fn booted<'a>(&'a self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async {
            // Before `migrate` creates its table there's nothing to load, which mustn't stop a boot.
            if let Err(error) = content_model::load().await {
                tracing::debug!(%error, "no stored content types loaded");
            }
            if laravel::config().app.env != laravel::config::app::Environment::Testing {
                content_model::keep_loaded();
            }
        })
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn DashboardHooks>(self);
        extensions.add::<dyn SeedHooks>(self);
        extensions.add::<dyn MediaHooks>(self);
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        permissions::DECLARED
    }

    fn permission_prefixes(&self) -> &'static [&'static str] {
        permissions::PREFIXES
    }

    fn site_scoped(&self) -> &'static [Scoped] {
        &[
            Scoped::Site("content_model", "content_models"),
            Scoped::Site("content_global", "content_globals"),
            Scoped::Site("page", "pages"),
            Scoped::Page("page_change", "page_changes"),
            Scoped::Page("revision", "page_revisions"),
        ]
    }

    fn permissions_now(&self) -> Vec<(Permission, &'static str)> {
        content_model::site_permissions()
            .into_iter()
            .filter_map(|permission| Some((permission, content_model::permission_label(permission.key())?)))
            .collect()
    }

    fn permission_text(&self, key: &str) -> Option<(String, String)> {
        let (template, plural) = content_model::permission_template(key)?;
        let locale = i18n::current();
        Some((
            i18n::translate_with(&locale, template, &[("type", plural)]),
            i18n::trans("Content types"),
        ))
    }

    /// The home page, live pages with their translations, content type lists and tags.
    fn public_pages(&self) -> PublicPagesFuture<'_> {
        Box::pin(public_pages::listed())
    }

    fn site_overview<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(overview::site_overview(user))
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        &tools::TOOLS
    }

    /// Site templates read the site's globals (Admin → Globals) as `modules.pages.globals.{key}.{field}`.
    fn shared_props<'a>(&'a self, bundle: Bundle, locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            if bundle != Bundle::Site {
                return Ok(None);
            }
            Ok(Some(json!({ "globals": globals::shown(locale).await? })))
        })
    }

    /// The modules' content types this person may view, for the admin sidebar.
    fn props_for<'a>(&'a self, bundle: Bundle, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            if bundle != Bundle::Admin {
                return Ok(None);
            }
            let mut visible = Vec::new();
            for kind in content_types::added() {
                if kind.allows(user, Action::View).await? {
                    visible.push(kind);
                }
            }
            Ok(Some(json!({ "content_types": visible })))
        })
    }

    fn channels(&self, channels: &mut Channels) {
        channels.presence("pages.{page}", page_editors);
    }

    fn cacheable_routes(&self) -> Vec<String> {
        cacheable_routes()
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            site_routes(route);
        }
        if role.serves_admin() {
            admin_routes(route);
        }
    }
}

impl AccountHooks for Pages {
    /// The pages and posts they wrote, for their data export.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let pages: Vec<serde_json::Value> = Page::on_site()
                .filter(Page::author_id.eq(user.id))
                .get()
                .await?
                .into_iter()
                .map(
                    |page| json!({ "id": page.id, "title": page.title, "path": page.address(), "status": page.status }),
                )
                .collect();
            Ok(Some(json!({ "pages_written": pages })))
        })
    }
}

impl DashboardHooks for Pages {
    fn dashboard(&self, user: &User) -> Option<Card> {
        Some(Box::pin(overview::approvals(user.clone())))
    }

    fn overview_tiles<'a>(&'a self, user: &'a User) -> TilesFuture<'a> {
        Box::pin(overview::tiles(user))
    }

    fn activity_link<'a>(&'a self, subject_type: &'a str, id: u64, _user: &'a User) -> LinkFuture<'a> {
        Box::pin(overview::activity_link(subject_type, id))
    }
}

impl SeedHooks for Pages {
    fn seed(&self) -> Task<'_> {
        Box::pin(seeding::seed())
    }

    fn demo(&self) -> Task<'_> {
        Box::pin(seeding::demo())
    }

    fn showcase(&self) -> Task<'_> {
        Box::pin(seeding::showcase())
    }
}

/// The pages and posts that use files, for the media library's "Used in" and unused filter.
impl MediaHooks for Pages {
    fn media_uses(&self) -> MediaUsesFuture<'_> {
        Box::pin(media_uses::all())
    }
}

/// The public pages' routes, which change only when stored content does (scheduled pages refresh
/// the content cache as they go live, `pages:publish-scheduled`).
fn cacheable_routes() -> Vec<String> {
    let mut routes = Vec::new();
    if !crate::hooks::home_served(&enabled(&laravel::config())) {
        routes.push("/".to_owned());
    }
    for route in [
        "/pages/{*path}",
        "/{locale}/pages/{*path}",
        "/blog",
        "/blog/{*path}",
        "/{locale}/blog/{*path}",
    ] {
        routes.push(route.to_owned());
    }
    for kind in crate::hooks::content_types(installed()) {
        if !kind.own_list {
            routes.push(format!("/{}", kind.prefix));
        }
        routes.push(format!("/{}/{{*path}}", kind.prefix));
        routes.push(format!("/{{locale}}/{}/{{*path}}", kind.prefix));
    }
    routes.push("/tags/{slug}".to_owned());

    routes
}

fn site_routes(route: &mut Router) {
    // A switched-on module that serves the home page itself (`PageHooks::serves_home`) takes `/`;
    // one that is only installed leaves it here.
    if !crate::hooks::home_served(&cms_kernel::modules::routing()) {
        route.get("/", home::show);
    }
    route.get("/pages/{*path}", pages::show);
    route.get("/{locale}/pages/{*path}", page_translations::show);
    route.get("/blog", posts::index);
    route.get("/blog/{*path}", posts::show);
    route.get("/{locale}/blog/{*path}", posts::translated);
    // The modules' content types (`PageHooks::content_types`); a switched-off module's answer 404.
    for kind in crate::hooks::content_types(installed()) {
        if !kind.own_list {
            route.get(&format!("/{}", kind.prefix), content_lists::index);
        }
        route.get(&format!("/{}/{{*path}}", kind.prefix), content_lists::show);
        route.get(
            &format!("/{{locale}}/{}/{{*path}}", kind.prefix),
            content_lists::translated,
        );
    }
    route.get("/tags/{slug}", tags::show);

    // Types defined in the admin have no routes of their own (see `content_lists::defined`).
    route.fallback(content_lists::defined);
}

/// Behind the same guards as the core's admin pages.
fn admin_routes(route: &mut Router) {
    route
        .prefix("/admin")
        .middleware((
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_verified_email,
            require_staff_two_factor,
        ))
        .group(|route| {
            route.get("/pages", admin::pages::index);
            route.get("/pages/create", admin::pages::create);
            route.post("/pages", admin::pages::store).middleware(precognitive);
            route.get("/pages/trash", admin::trashed_pages::index);
            route.put("/pages/trash/{page}", admin::trashed_pages::update);
            route.delete("/pages/trash/{page}", admin::trashed_pages::destroy);
            route.get("/pages/{page}/edit", admin::pages::edit);
            route
                .put("/pages/{page}", admin::pages::update)
                .middleware(precognitive);
            route.delete("/pages/{page}", admin::pages::destroy);
            route.post("/pages/{page}/copies", admin::page_copies::store);
            route
                .post("/pages/{page}/lock", admin::page_locks::store)
                .middleware(Throttle::per_minute(30).bucket("page-locks"));
            route.delete("/pages/{page}/lock", admin::page_locks::destroy);
            route.put("/pages/{page}/revisions/{revision}", admin::page_revisions::update);
            route
                .put("/pages/{page}/translations/{locale}", admin::page_translations::update)
                .middleware(precognitive);
            route.delete("/pages/{page}/translations/{locale}", admin::page_translations::destroy);
            route.post(
                "/page-changes/{page_change}/approval",
                admin::page_change_approvals::store,
            );
            route.delete("/page-changes/{page_change}", admin::page_changes::destroy);
            route.get("/block-types", admin::block_types::index);
            route
                .post("/markdown-previews", admin::markdown_previews::store)
                .middleware(Throttle::per_minute(120).bucket("markdown-previews"));
            route
                .post("/content-checks", admin::content_checks::store)
                .middleware(Throttle::per_minute(120).bucket("content-checks"));
            route.get("/page-search", admin::page_search::index);
            // The editors' file picker: anyone who edits or creates pages, not only media managers.
            route.get("/media-library", admin::media_library::index);
            route
                .get("/slug-suggestions", admin::slug_suggestions::index)
                .middleware(Throttle::per_minute(240).bucket("slug-suggestions"));
            route.get("/content/{content_type}", admin::entries::index);
            route.get("/content/{content_type}/create", admin::entries::create);
            route
                .post("/content/{content_type}", admin::entries::store)
                .middleware((admin::entries::may(Action::Create), precognitive));
            route.get("/content/{content_type}/{page}/edit", admin::entries::edit);
            route
                .put("/content/{content_type}/{page}", admin::entries::update)
                .middleware((admin::entries::may(Action::Edit), precognitive));
            route.delete("/content/{content_type}/{page}", admin::entries::destroy);

            route
                .middleware(require_permission(crate::permissions::CONTENT_MODEL_MANAGE))
                .group(|route| {
                    route.get("/content-model", admin::content_models::index);
                    route.get("/content-model/create", admin::content_models::create);
                    route
                        .post("/content-model", admin::content_models::store)
                        .middleware(precognitive);
                    route.get("/content-model/{content_model}/edit", admin::content_models::edit);
                    route
                        .put("/content-model/{content_model}", admin::content_models::update)
                        .middleware(precognitive);
                    route.delete("/content-model/{content_model}", admin::content_models::destroy);
                    route.get("/content-model/globals/create", admin::global_definitions::create);
                    route
                        .post("/content-model/globals", admin::global_definitions::store)
                        .middleware(precognitive);
                    route.get(
                        "/content-model/globals/{content_global}/edit",
                        admin::global_definitions::edit,
                    );
                    route
                        .put(
                            "/content-model/globals/{content_global}",
                            admin::global_definitions::update,
                        )
                        .middleware(precognitive);
                    route.delete(
                        "/content-model/globals/{content_global}",
                        admin::global_definitions::destroy,
                    );
                });

            route
                .middleware(require_permission(crate::permissions::GLOBALS_EDIT))
                .group(|route| {
                    route.get("/globals", admin::globals::index);
                    route.get("/globals/{content_global}/edit", admin::globals::edit);
                    route
                        .put("/globals/{content_global}", admin::globals::update)
                        .middleware(precognitive);
                });
        });
}

/// Who else has this page's editor open. Members see each other's name only.
async fn page_editors(page: Page, user: Authenticated<User>) -> laravel::Result<Option<Member>> {
    if !user.can(PagePolicy::update, &page).await? || user.owes_two_factor().await? {
        return Ok(None);
    }

    Ok(Some(Member::new(
        user.id.to_string(),
        json!({ "id": user.id, "name": user.name }),
    )?))
}
