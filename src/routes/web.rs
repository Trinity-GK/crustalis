use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;

use crate::config::cms::AppRole;
use crate::http::handlers::impersonations::forbid_while_impersonating;
use crate::http::handlers::{
    account_choices, account_exports, accounts, admin, browser_sessions, content_lists, dashboard, email_verifications,
    health, home, image_variants, impersonations, locales, page_translations, pages, passkey_challenges,
    passkey_logins, passkey_registrations, passkeys, password, password_confirmations, password_reset_links,
    password_resets, posts, profile, recovery_codes, registrations, seo, sessions, tags, two_factor,
    two_factor_challenges, two_factor_confirmations,
};
use crate::http::middleware::{
    require_password, require_permission, require_permission_everywhere, require_staff_two_factor,
    require_verified_email,
};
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

    if role.serves_site() {
        site(route, modules);
    } else {
        route.get("/", async || Redirect::to("/admin"));
    }

    sign_in(route, role);
    account(route);

    if role.serves_admin() {
        admin(route);
    } else if role.answers_admin() {
        crate::admin::routes(route);
    }

    crate::modules::routes(route, role, modules);

    // Types defined in the admin have no routes of their own (see `content_lists::defined`).
    route
        .fallback(content_lists::defined)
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
    // The modules' content types (`Module::content_types`).
    for module in modules {
        for kind in module.content_types() {
            route.get(&format!("/{}", kind.prefix), content_lists::index);
            route.get(&format!("/{}/{{*path}}", kind.prefix), content_lists::show);
            route.get(
                &format!("/{{locale}}/{}/{{*path}}", kind.prefix),
                content_lists::translated,
            );
        }
    }
    route.get("/tags/{slug}", tags::show);
    route.get("/sitemap.xml", seo::sitemap);
    route.get("/robots.txt", seo::robots);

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

        route
            .middleware(Throttle::per_minute(20).bucket("passkey-login"))
            .group(|route| {
                route.post("/login/passkey/options", passkey_challenges::store);
                route.post("/login/passkey", passkey_logins::store);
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

fn account(route: &mut Router) {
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
            .middleware((Throttle::per_minute(6).bucket("confirm-password"), password_guesses()));

        route.middleware(forbid_while_impersonating).group(|route| {
            route.get("/settings/profile", profile::edit);
            route
                .put("/settings/profile", profile::update)
                .middleware((Throttle::per_minute(6).bucket("profile"), password_guesses()));
            route
                .put("/settings/account-choices", account_choices::update)
                .middleware(Throttle::per_minute(10).bucket("account-choices"));
            route.get("/settings/password", password::edit);
            route
                .put("/settings/password", password::update)
                .middleware((Throttle::per_minute(6).bucket("password"), password_guesses()));

            route
                .middleware(Throttle::per_minute(10).bucket("two-factor-settings"))
                .group(|route| {
                    route.get("/settings/two-factor", two_factor::show);
                    route
                        .post("/settings/two-factor", two_factor::store)
                        .middleware(password_guesses());
                    route
                        .delete("/settings/two-factor", two_factor::destroy)
                        .middleware(password_guesses());
                    route.post("/settings/two-factor/confirmation", two_factor_confirmations::store);
                    route.post("/settings/two-factor/recovery-codes", recovery_codes::store);
                });

            // The export downloads a file: asked here, the password confirmation can't land a
            // background (Inertia) visit on it.
            route
                .get("/settings/account", accounts::show)
                .middleware(require_password);
            route
                .get("/settings/account/export", account_exports::show)
                .middleware((require_password, Throttle::per_minute(3).bucket("account-export")));
            route
                .delete("/settings/account", accounts::destroy)
                .middleware((Throttle::per_minute(6).bucket("account-delete"), password_guesses()));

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
                .middleware((Throttle::per_minute(6).bucket("sessions"), password_guesses()));
            route
                .delete("/settings/sessions/{id}", browser_sessions::destroy)
                .middleware(require_password);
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
            route.get("/media-library", admin::media_library::index);
            route.get("/page-search", admin::page_search::index);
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
                .middleware(require_permission(Permission::ContentModelManage))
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
                .middleware(require_permission(Permission::GlobalsEdit))
                .group(|route| {
                    route.get("/globals", admin::globals::index);
                    route.get("/globals/{content_global}/edit", admin::globals::edit);
                    route
                        .put("/globals/{content_global}", admin::globals::update)
                        .middleware(precognitive);
                });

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
                    // The forms whose saving asks for the password ask when they open, so nothing typed
                    // is lost on the way to /confirm-password.
                    route
                        .get("/users/create", admin::users::create)
                        .middleware(require_password);
                    route
                        .post("/users", admin::users::store)
                        .middleware((require_password, precognitive));
                    route
                        .get("/users/{user}/edit", admin::users::edit)
                        .middleware(require_password);
                    route
                        .put("/users/{user}", admin::users::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/users/{user}", admin::users::destroy)
                        .middleware(require_password);
                    route
                        .put("/users/{user}/site-roles", admin::user_site_roles::update)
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
                    route
                        .get("/roles/create", admin::roles::create)
                        .middleware(require_password);
                    route
                        .post("/roles", admin::roles::store)
                        .middleware((require_password, precognitive));
                    route
                        .get("/roles/{role}/edit", admin::roles::edit)
                        .middleware(require_password);
                    route
                        .put("/roles/{role}", admin::roles::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/roles/{role}", admin::roles::destroy)
                        .middleware(require_password);
                });

            route
                .middleware(require_permission(Permission::SettingsManage))
                .group(|route| {
                    route.get("/settings", admin::settings::edit);
                    route.put("/settings", admin::settings::update).middleware(precognitive);
                    route.get("/settings/modules/{module}", admin::module_settings::edit);
                    route.put("/settings/modules/{module}", admin::module_settings::update);
                });

            // One mail provider sends for every site, so it takes the permission on every site.
            route
                .middleware(require_permission_everywhere(Permission::SettingsManage))
                .group(|route| {
                    route
                        .get("/settings/email", admin::mail_settings::edit)
                        .middleware(require_password);
                    route
                        .put("/settings/email", admin::mail_settings::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/settings/email", admin::mail_settings::destroy)
                        .middleware(require_password);
                    route
                        .post("/settings/email/backups", admin::mail_backups::store)
                        .middleware((require_password, precognitive));
                    route
                        .put("/settings/email/backups/{mail_setting}", admin::mail_backups::update)
                        .middleware((require_password, precognitive));
                    route
                        .delete("/settings/email/backups/{mail_setting}", admin::mail_backups::destroy)
                        .middleware(require_password);
                    route
                        .get("/settings/email/domain-check", admin::mail_domain_checks::show)
                        .middleware(Throttle::per_minute(20).bucket("mail-domain-check"));
                    route
                        .post("/settings/email/test", admin::mail_tests::store)
                        .middleware((require_password, Throttle::per_minute(5).bucket("mail-test")));
                });

            route
                .get("/audit", admin::audit_logs::index)
                .middleware(require_permission(Permission::AuditView));

            // Admins only; the handlers check.
            route.get("/sites", admin::sites::index);
            route
                .get("/sites/create", admin::sites::create)
                .middleware(require_password);
            route
                .post("/sites", admin::sites::store)
                .middleware((require_password, precognitive));
            route
                .get("/sites/{site}/edit", admin::sites::edit)
                .middleware(require_password);
            route
                .put("/sites/{site}", admin::sites::update)
                .middleware((require_password, precognitive));

            // Failed jobs and backups are the whole installation's, every site's data included.
            route
                .middleware(require_permission_everywhere(Permission::SystemManage))
                .group(|route| {
                    route.get("/system", admin::system::show).middleware(require_password);
                    route.get("/modules", admin::modules::index);
                    route.post("/system/jobs/{job}/retry", admin::system::retry);
                    route
                        .post("/system/update-checks", admin::update_checks::store)
                        .middleware(Throttle::per_minute(5).bucket("update-checks"));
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

/// Every form that asks for the current password shares this, on top of its own limit, so someone
/// holding a session can't guess the password by spreading tries over several forms.
fn password_guesses() -> Throttle {
    Throttle::per_hour(30).bucket("current-password")
}
