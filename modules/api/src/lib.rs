//! The headless API (docs/features/api.md): personal access tokens under Settings → API tokens,
//! apps staff register that people connect with the oauth module's sign-in (`apps`),
//! token-authenticated endpoints under `/api/v1`, their OpenAPI document and reference page, and
//! Admin → Settings → API, where staff choose what the API may do on their site and make
//! integrations for servers (`admin::integrations`). Off with
//! `API_ENABLED=false`, removed with `npm run module:remove api`.

pub mod admin;
pub mod apps;
pub mod comments;
pub mod connected_apps;
pub mod content;
pub mod docs;
pub mod endpoints;
pub mod guard;
pub mod idempotency;
pub mod legacy;
pub mod media;
pub mod models;
pub mod problem;
pub mod scopes;
pub mod settings;
pub mod tokens;
pub mod writes;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::event::{Event, listener};
use laravel::http::middleware::{LimitBody, Throttle};
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::{Value, json};

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::events::SignedOutElsewhere;
use cms_kernel::http::middleware::{
    forbid_while_impersonating, require_password, require_permission, require_staff_two_factor, require_verified_email,
};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture};
use cms_kernel::support::i18n::Bundle;
use cms_module_oauth::hooks::OauthHooks;

use crate::guard::ApiTokens;
use crate::models::PersonalAccessToken;

pub static MODULE: Api = Api;

pub const MANAGE: Permission = Permission::Module("api.manage");

/// The largest JSON body a write takes.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

pub struct Api;

#[derive(Debug, Clone, Section)]
pub struct ApiConfig {
    /// Whether the token-authenticated API, its docs and Settings → API tokens are served.
    #[env("API_ENABLED", default = true)]
    pub enabled: bool,
    /// When `api:prune` runs, as a cron expression in UTC; `off` stops it.
    #[env("SCHEDULE_API_PRUNE", default = "20 4 * * *")]
    pub prune_schedule: String,
}

pub fn enabled() -> bool {
    laravel::config().section::<ApiConfig>().enabled
}

/// Registers API routes under `/api/v1`, from any module's `api_routes`: each request needs a
/// token for this site, is throttled, and gets its errors as problem details. Writes also pass
/// [`writes::writes`]: browser origins staff allow, and the write limits. Handlers check the
/// scope they need with [`guard::require_scope`]; a module declares its scopes with
/// [`scopes::ApiHooks`].
pub fn v1(route: &mut Router, register: impl FnOnce(&mut Router)) {
    route
        .prefix("/v1")
        .middleware((problem::problem_details, guarded(), writes::writes))
        .group(register);
}

/// `Authorization: Bearer cms_…` with a personal access token or an app's access token, throttled
/// per token owner.
/// Requests are first throttled per address, so ones with bad tokens (each costing a hash and a
/// lookup) are limited too.
fn guarded() -> laravel::http::MiddlewareGroup {
    laravel::http::MiddlewareGroup::new()
        .with(Throttle::per_minute(120).bucket("api-address"))
        .with(Authenticate::via::<ApiTokens>())
        .with(Throttle::per_minute(60).bucket("api"))
}

impl Module for Api {
    fn name(&self) -> &'static str {
        "api"
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ApiConfig>().enabled
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
        extensions.add::<dyn OauthHooks>(self);
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/api/docs", docs::show);
            route.get("/.well-known/oauth-protected-resource/api/v1", apps::resource_metadata);
            // Like the kernel's account pages, not while staff view the site as this customer.
            route
                .middleware((Authenticate, forbid_while_impersonating, require_verified_email))
                .group(|route| {
                    route.get("/settings/api-tokens", tokens::index);
                    route
                        .post("/settings/api-tokens", tokens::store)
                        .middleware((require_password, Throttle::per_minute(6).bucket("api-tokens")));
                    route.delete("/settings/api-tokens/{personal_access_token}", tokens::destroy);
                    route.delete("/settings/connected-apps/{oauth_connection}", connected_apps::destroy);
                });
        }
        if role.serves_admin() {
            // The same guards as the core's admin pages, plus the module's own permission. The
            // screen asks for the password as it opens, so nothing typed is lost to the prompt.
            route
                .prefix("/admin/api")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index).middleware(require_password);
                    route.put("/", admin::update).middleware(require_password);
                    route
                        .delete("/tokens/{personal_access_token}", admin::tokens::destroy)
                        .middleware(require_password);
                    route.post("/apps", admin::apps::store).middleware(require_password);
                    route
                        .put("/apps/{oauth_client}", admin::apps::update)
                        .middleware(require_password);
                    route
                        .delete("/apps/{oauth_client}", admin::apps::destroy)
                        .middleware(require_password);
                    route
                        .delete("/apps/{oauth_client}/connections", admin::app_connections::destroy)
                        .middleware(require_password);
                    route
                        .post("/integrations", admin::integrations::store)
                        .middleware(require_password);
                    route
                        .put("/integrations/{personal_access_token}", admin::integrations::update)
                        .middleware(require_password);
                    route
                        .delete("/integrations/{personal_access_token}", admin::integrations::destroy)
                        .middleware(require_password);
                    route
                        .post(
                            "/integrations/{personal_access_token}/token",
                            admin::integrations::rotate,
                        )
                        .middleware(require_password);
                });
        }
    }

    fn api_routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.middleware(problem::problem_details).group(|route| {
                route.get("/openapi.json", docs::index);
                route.middleware(guarded()).group(|route| {
                    route.get("/me", legacy::me);
                    route.get("/pages", legacy::pages);
                });
            });
            v1(route, |route| {
                route.get("/me", endpoints::me);
                route.get("/pages", endpoints::pages);
                route.middleware(LimitBody::bytes(MAX_BODY_BYTES)).group(|route| {
                    route.get("/content/{type}", content::index);
                    route.post("/content/{type}", content::store);
                    route.get("/content/{type}/{id}", content::show);
                    route.patch("/content/{type}/{id}", content::update);
                    route.delete("/content/{type}/{id}", content::destroy);
                    route.put(
                        "/content/{type}/{id}/translations/{locale}",
                        content::translations::update,
                    );
                    // Answer 404 while the comments module is off.
                    route.get("/comments", comments::index);
                    route.patch("/comments/{id}", comments::update);
                });
                route
                    .post("/media", media::store)
                    .middleware(LimitBody::bytes(media::MAX_BODY_BYTES));
            });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage the API: what it may write, and everyone's tokens")]
    }

    /// Recording when a token was last used, or an answer kept for retries, isn't a change any
    /// page shows.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["personal_access_tokens", "api_idempotency_keys"]
    }

    /// Tells Settings (resources/js/site/settings-nav.ts) whether to list API tokens, and the
    /// admin's navigation whether to list Settings → API.
    fn props(&self, _bundle: Bundle) -> Option<Value> {
        Some(json!({ "enabled": enabled() }))
    }
}

impl AccountHooks for Api {
    /// Their tokens' names, abilities and dates; never the hashes.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let tokens = exported(user).await?;
            Ok((tokens.as_array().is_some_and(|tokens| !tokens.is_empty())).then_some(tokens))
        })
    }
}

/// Deletes the answers kept for `Idempotency-Key` retries once they're a day old.
#[command("api:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let deleted = idempotency::prune().await?;
    console.info(format!(
        "Deleted {deleted} idempotency key(s) older than {} hours.",
        idempotency::KEEP_HOURS
    ));
    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    let api = config.section::<ApiConfig>();
    if !api.enabled {
        return;
    }
    if let Some(expression) = ScheduleConfig::when(&api.prune_schedule) {
        schedule
            .command("api:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}

/// A new password, signing out other devices or turning on two-factor signs every API client
/// out, as it does the browsers.
#[listener]
pub async fn revoke_tokens_on_sign_out(event: Event<SignedOutElsewhere>) {
    if let Err(error) = PersonalAccessToken::revoke_all(event.user_id).await {
        laravel::report(error);
    }
}

async fn exported(user: &User) -> laravel::Result<Value> {
    Ok(PersonalAccessToken::query()
        .filter(PersonalAccessToken::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|token| {
            json!({
                "name": token.name,
                "abilities": token.abilities,
                "last_used_at": token.last_used_at,
                "expires_at": token.expires_at,
                "created_at": token.created_at,
            })
        })
        .collect())
}
