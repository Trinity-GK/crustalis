use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitBody, PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::config::cms::AppRole;
use crate::http::handlers::impersonations::forbid_while_impersonating;
use crate::http::handlers::{
    account_exports, accounts, admin, api_docs, api_tokens, browser_sessions, consent_records, contact_messages,
    csp_reports, dashboard, email_verifications, feeds, health, home, image_variants, impersonations, locales,
    magic_link_logins, magic_links, og_images, page_previews, page_translations, pages, passkey_challenges,
    passkey_logins, passkey_registrations, passkeys, password, password_confirmations, password_reset_links,
    password_resets, posts, profile, recovery_codes, registrations, search, seo, sessions, social_logins, tag_feeds,
    tags, two_factor, two_factor_challenges, two_factor_confirmations, web_app,
};
use crate::http::middleware::{require_password, require_permission, require_staff_two_factor, require_verified_email};
use crate::http::precognition::precognitive;
use crate::models::Permission;

/// The site and admin services share accounts, sign-in and settings; each registers only its own
/// pages, so the public container has no admin routes at all (and the reverse).
pub fn routes(route: &mut Router, role: AppRole, modules: &[&'static dyn crate::modules::Module]) {
    route
        .get("/health", health::show)
        .middleware(Throttle::per_minute(60).bucket("health"))
        .without_middleware::<PreventRequestForgery>();
    route.put("/locale", locales::update);
    // Both services: page bodies (and their previews in the admin) use these addresses.
    route
        .get("/img/{media}/{variant}", image_variants::show)
        .middleware(Throttle::per_minute(300).bucket("images"))
        .without_middleware::<PreventRequestForgery>();

    // Browsers post policy violations without a session or CSRF token (see security_headers).
    route
        .post("/csp-reports", csp_reports::store)
        .middleware((
            Throttle::per_minute(30).bucket("csp-reports"),
            LimitBody::bytes(32 * 1024),
        ))
        .without_middleware::<PreventRequestForgery>();

    if role.serves_site() {
        site(route, modules);
    } else {
        route.get("/", async || Redirect::to("/admin"));
    }

    sign_in(route, role);
    account(route, role);

    if role.serves_admin() {
        admin(route);
    }

    crate::modules::routes(route, role, modules);

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}

fn site(route: &mut Router, modules: &[&'static dyn crate::modules::Module]) {
    if !modules.iter().any(|module| module.serves_home()) {
        route.get("/", home::show);
    }
    route.get("/pages/{*path}", pages::show);
    route.get("/{locale}/pages/{*path}", page_translations::show);
    route.get("/blog", posts::index);
    route.get("/blog/{*path}", posts::show);
    route.get("/{locale}/blog/{*path}", posts::translated);
    route
        .get("/search", search::index)
        .middleware(Throttle::per_minute(60).bucket("search"));
    route.get("/contact", contact_messages::create);
    route
        .post("/contact", contact_messages::store)
        .middleware((precognitive, Throttle::per_minute(5).bucket("contact")));
    route.get("/tags/{slug}", tags::show);
    route.get("/feed.xml", feeds::show);
    route.get("/tags/{slug}/feed.xml", tag_feeds::show);
    route.get("/sitemap.xml", seo::sitemap);
    route
        .get("/preview/{token}", page_previews::show)
        .middleware(Throttle::per_minute(60).bucket("preview"));
    route
        .post("/consent", consent_records::store)
        .middleware(Throttle::per_minute(10).bucket("consent"));
    route
        .get("/og/site.png", og_images::site)
        .middleware(Throttle::per_minute(60).bucket("og-images"));
    route
        .get("/og/pages/{page}/card.png", og_images::page)
        .middleware(Throttle::per_minute(60).bucket("og-images"));
    route.get("/api/docs", api_docs::show);
    route.get("/robots.txt", seo::robots);
    route.get("/manifest.webmanifest", web_app::manifest);
    route
        .get("/icons/{icon}", web_app::icon)
        .middleware(Throttle::per_minute(60).bucket("og-images"));
    route.get("/sw.js", web_app::service_worker);
    route.get("/offline", web_app::offline);

    route
        .get("/impersonate/{token}", impersonations::show)
        .middleware(Throttle::per_minute(10).bucket("impersonate"));
    route
        .post("/impersonate/stop", impersonations::destroy)
        .middleware(Authenticate);

    // `npm run make:page` adds public pages above this line.
}

fn sign_in(route: &mut Router, role: AppRole) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", sessions::create);
        route
            .post("/login", sessions::store)
            .middleware(Throttle::per_minute(10).bucket("login"));

        if role.serves_site() {
            route.get("/register", registrations::create);
            route
                .post("/register", registrations::store)
                .middleware(Throttle::per_hour(10).bucket("register"));
        }

        route.get("/login/link", magic_links::create);
        route
            .post("/login/link", magic_links::store)
            .middleware(Throttle::per_minute(3).bucket("magic-links"));
        route
            .middleware(Throttle::per_minute(10).bucket("magic-link-logins"))
            .group(|route| {
                route.get("/login/link/{token}", magic_link_logins::show);
                route.post("/login/link/{token}", magic_link_logins::store);
            });

        route
            .middleware(Throttle::per_minute(20).bucket("passkey-login"))
            .group(|route| {
                route.post("/login/passkey/options", passkey_challenges::store);
                route.post("/login/passkey", passkey_logins::store);
            });

        route
            .middleware(Throttle::per_minute(20).bucket("social-login"))
            .group(|route| {
                route.get("/auth/{provider}/redirect", social_logins::create);
                route.get("/auth/{provider}/callback", social_logins::show);
            });

        route.get("/forgot-password", password_reset_links::create);
        route
            .post("/forgot-password", password_reset_links::store)
            .middleware(Throttle::per_minute(3).bucket("password-reset-links"));

        route.get("/reset-password/{token}", password_resets::create);
        route
            .post("/reset-password", password_resets::store)
            .middleware(Throttle::per_minute(5).bucket("password-resets"));

        route.get("/two-factor-challenge", two_factor_challenges::create);
        route
            .post("/two-factor-challenge", two_factor_challenges::store)
            .middleware(Throttle::per_minute(10).bucket("two-factor-challenge"));
    });
}

fn account(route: &mut Router, role: AppRole) {
    route.middleware(Authenticate).group(|route| {
        route.post("/logout", sessions::destroy);
        route
            .get("/dashboard", dashboard::show)
            .middleware(require_verified_email);

        route.get("/verify-email", email_verifications::create);
        route
            .post("/verify-email", email_verifications::store)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", email_verifications::show)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));

        route.get("/confirm-password", password_confirmations::create);
        route
            .post("/confirm-password", password_confirmations::store)
            .middleware(Throttle::per_minute(6).bucket("confirm-password"));

        route.middleware(forbid_while_impersonating).group(|route| {
            route.get("/settings/profile", profile::edit);
            route
                .put("/settings/profile", profile::update)
                .middleware(Throttle::per_minute(6).bucket("profile"));
            route.get("/settings/password", password::edit);
            route
                .put("/settings/password", password::update)
                .middleware(Throttle::per_minute(6).bucket("password"));

            route
                .middleware(Throttle::per_minute(10).bucket("two-factor-settings"))
                .group(|route| {
                    route.get("/settings/two-factor", two_factor::show);
                    route.post("/settings/two-factor", two_factor::store);
                    route.delete("/settings/two-factor", two_factor::destroy);
                    route.post("/settings/two-factor/confirmation", two_factor_confirmations::store);
                    route.post("/settings/two-factor/recovery-codes", recovery_codes::store);
                });

            route.get("/settings/account", accounts::show);
            route
                .get("/settings/account/export", account_exports::show)
                .middleware((require_password, Throttle::per_minute(3).bucket("account-export")));
            route
                .delete("/settings/account", accounts::destroy)
                .middleware(Throttle::per_minute(6).bucket("account-delete"));

            route
                .middleware((require_password, Throttle::per_minute(10).bucket("passkeys")))
                .group(|route| {
                    route.get("/settings/passkeys", passkeys::index);
                    route.post("/settings/passkeys/options", passkey_registrations::store);
                    route.post("/settings/passkeys", passkeys::store);
                    route.put("/settings/passkeys/{passkey}", passkeys::update);
                    route.delete("/settings/passkeys/{passkey}", passkeys::destroy);
                });

            route.get("/settings/sessions", browser_sessions::index);
            route
                .delete("/settings/sessions", browser_sessions::destroy_others)
                .middleware(Throttle::per_minute(6).bucket("sessions"));
            route
                .delete("/settings/sessions/{id}", browser_sessions::destroy)
                .middleware(require_password);

            if role.serves_site() {
                route.middleware(require_verified_email).group(|route| {
                    route.get("/settings/api-tokens", api_tokens::index);
                    route
                        .post("/settings/api-tokens", api_tokens::store)
                        .middleware((require_password, Throttle::per_minute(6).bucket("api-tokens")));
                    route.delete("/settings/api-tokens/{personal_access_token}", api_tokens::destroy);
                });
            }
        });
    });
}

fn admin(route: &mut Router) {
    route
        .prefix("/admin")
        .middleware((
            Authenticate,
            require_permission(Permission::AdminAccess),
            require_verified_email,
            require_staff_two_factor,
        ))
        .group(|route| {
            route.get("/", admin::dashboard::show);
            route.put("/current-site", admin::current_site::update);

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
            route.post("/pages/{page}/previews", admin::page_previews::store);
            route.delete("/pages/{page}/previews/{preview}", admin::page_previews::destroy);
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
            route
                .post("/markdown-previews", admin::markdown_previews::store)
                .middleware(Throttle::per_minute(120).bucket("markdown-previews"));
            route
                .post("/content-checks", admin::content_checks::store)
                .middleware(Throttle::per_minute(120).bucket("content-checks"));
            route.get("/media-library", admin::media_library::index);
            route.get("/page-search", admin::page_search::index);
            route.get("/calendar", admin::calendar::index);
            route.put("/calendar/{page}", admin::schedules::update);
            route.get("/content/{content_type}", admin::entries::index);
            route.get("/content/{content_type}/create", admin::entries::create);
            route
                .post("/content/{content_type}", admin::entries::store)
                .middleware(precognitive);
            route.get("/content/{content_type}/{page}/edit", admin::entries::edit);
            route
                .put("/content/{content_type}/{page}", admin::entries::update)
                .middleware(precognitive);
            route.delete("/content/{content_type}/{page}", admin::entries::destroy);

            route
                .middleware(require_permission(Permission::MediaManage))
                .group(|route| {
                    route.get("/media", admin::media::index);
                    route
                        .post("/media", admin::media::store)
                        .middleware(Throttle::per_minute(30).bucket("media-uploads"));
                    route.put("/media/{media}", admin::media::update);
                    route.post("/media/sizes", admin::media_sizes::store);
                    route.put("/media/{media}/framing", admin::media_framing::update);
                    route.post("/media/moves", admin::media_moves::store);
                    route.post("/media-folders", admin::media_folders::store);
                    route.put("/media-folders/{media_folder}", admin::media_folders::update);
                    route.delete("/media-folders/{media_folder}", admin::media_folders::destroy);
                    route.delete("/media/{media}", admin::media::destroy);
                });

            route
                .middleware(require_permission(Permission::UsersManage))
                .group(|route| {
                    route.get("/users", admin::users::index);
                    route.get("/users/create", admin::users::create);
                    route.post("/users", admin::users::store).middleware(precognitive);
                    route.get("/users/{user}/edit", admin::users::edit);
                    route
                        .put("/users/{user}", admin::users::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/users/{user}", admin::users::destroy)
                        .middleware(require_password);
                    route
                        .delete("/users/{user}/two-factor", admin::two_factor_resets::destroy)
                        .middleware(require_password);
                    route
                        .post("/users/{user}/impersonate", impersonations::store)
                        .middleware(require_password);
                });

            route
                .middleware(require_permission(Permission::RolesManage))
                .group(|route| {
                    route.get("/roles", admin::roles::index);
                    route.get("/roles/create", admin::roles::create);
                    route
                        .post("/roles", admin::roles::store)
                        .middleware((require_password, precognitive));
                    route.get("/roles/{role}/edit", admin::roles::edit);
                    route
                        .put("/roles/{role}", admin::roles::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/roles/{role}", admin::roles::destroy)
                        .middleware(require_password);
                });

            route
                .middleware(require_permission(Permission::MessagesRead))
                .group(|route| {
                    route.get("/messages", admin::contact_messages::index);
                    route.get("/messages/{contact_message}", admin::contact_messages::show);
                    route.delete("/messages/{contact_message}", admin::contact_messages::destroy);
                });

            route
                .middleware(require_permission(Permission::MenusManage))
                .group(|route| {
                    route.get("/menus", admin::menu_items::index);
                    route.post("/menus", admin::menu_items::store).middleware(precognitive);
                    route
                        .put("/menus/{menu_item}", admin::menu_items::update)
                        .middleware(precognitive);
                    route.delete("/menus/{menu_item}", admin::menu_items::destroy);
                    route.put("/menus/{menu_item}/position", admin::menu_item_positions::update);
                });

            route
                .middleware(require_permission(Permission::SettingsManage))
                .group(|route| {
                    route.get("/settings", admin::settings::edit);
                    route.put("/settings", admin::settings::update).middleware(precognitive);
                    route.get("/settings/modules/{module}", admin::module_settings::edit);
                    route.put("/settings/modules/{module}", admin::module_settings::update);
                    route.get("/webhooks", admin::webhooks::index);
                    route.get("/webhooks/create", admin::webhooks::create);
                    route
                        .post("/webhooks", admin::webhooks::store)
                        .middleware((require_password, precognitive));
                    route
                        .get("/webhooks/{webhook}/edit", admin::webhooks::edit)
                        .middleware(require_password);
                    route
                        .put("/webhooks/{webhook}", admin::webhooks::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/webhooks/{webhook}", admin::webhooks::destroy)
                        .middleware(require_password);
                    route.get("/scripts", admin::third_party_scripts::index);
                    route.get("/scripts/create", admin::third_party_scripts::create);
                    route
                        .post("/scripts", admin::third_party_scripts::store)
                        .middleware((require_password, precognitive));
                    route.get("/scripts/{third_party_script}/edit", admin::third_party_scripts::edit);
                    route
                        .put("/scripts/{third_party_script}", admin::third_party_scripts::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/scripts/{third_party_script}", admin::third_party_scripts::destroy)
                        .middleware(require_password);
                    route
                        .post("/webhooks/{webhook}/ping", admin::webhook_pings::store)
                        .middleware(Throttle::per_minute(6).bucket("webhook-pings"));
                });

            route
                .get("/audit", admin::audit_logs::index)
                .middleware(require_permission(Permission::AuditView));

            route
                .middleware(require_permission(Permission::PagesView))
                .group(|route| {
                    route.get("/links", admin::links::index);
                    route
                        .post("/links/checks", admin::link_checks::store)
                        .middleware(Throttle::per_minute(2).bucket("link-checks"));
                });

            route
                .middleware(require_permission(Permission::RedirectsManage))
                .group(|route| {
                    route.get("/redirects", admin::redirects::index);
                    route.get("/redirects/create", admin::redirects::create);
                    route
                        .post("/redirects", admin::redirects::store)
                        .middleware(precognitive);
                    route.get("/redirects/{site_redirect}/edit", admin::redirects::edit);
                    route
                        .put("/redirects/{site_redirect}", admin::redirects::update)
                        .middleware(precognitive);
                    route.delete("/redirects/{site_redirect}", admin::redirects::destroy);
                    route.get("/not-found", admin::not_found_paths::index);
                    route.delete("/not-found/{not_found_path}", admin::not_found_paths::destroy);
                });

            route
                .get("/csp-reports", admin::csp_reports::index)
                .middleware(require_permission(Permission::CspReportsView));

            route
                .middleware(require_permission(Permission::ContentImport))
                .group(|route| {
                    route.get("/imports", admin::content_imports::index);
                    route
                        .post("/imports", admin::content_imports::store)
                        .middleware(Throttle::per_minute(10).bucket("imports"));
                    route.get("/imports/{content_import}", admin::content_imports::show);
                    route.post("/imports/{content_import}/run", admin::content_import_runs::store);
                });

            route
                .middleware(require_permission(Permission::SystemManage))
                .group(|route| {
                    route.get("/system", admin::system::show);
                    route.get("/modules", admin::modules::index);
                    route.post("/system/jobs/{job}/retry", admin::system::retry);
                    route.delete("/system/jobs/{job}", admin::system::forget);
                    route
                        .post("/system/backups", admin::system::backup)
                        .middleware((require_password, Throttle::per_minute(2).bucket("backups")));
                    route
                        .get("/system/backups/{name}", admin::system::download)
                        .middleware(require_password);
                });

            // `npm run make:page -- admin/…` adds admin pages above this line.
        });
}
