//! The headless API (docs/features/api.md): personal access tokens under Settings → API tokens,
//! token-authenticated endpoints under `/api/v1`, their OpenAPI document and reference page, and
//! Admin → Settings → API, where staff choose what the API may do on their site. Off with
//! `API_ENABLED=false`, removed with `npm run module:remove api`.

pub mod admin;
pub mod docs;
pub mod endpoints;
pub mod guard;
pub mod legacy;
pub mod models;
pub mod problem;
pub mod scopes;
pub mod settings;
pub mod tokens;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::event::{Event, listener};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::config::cms::AppRole;
use cms_kernel::events::SignedOutElsewhere;
use cms_kernel::http::middleware::{
    forbid_while_impersonating, require_password, require_permission, require_staff_two_factor, require_verified_email,
};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{Module, SectionFuture};
use cms_kernel::support::i18n::Bundle;

use crate::guard::ApiTokens;
use crate::models::PersonalAccessToken;

pub static MODULE: Api = Api;

pub const MANAGE: Permission = Permission::Module("api.manage");

pub struct Api;

#[derive(Debug, Clone, Section)]
pub struct ApiConfig {
    /// Whether the token-authenticated API, its docs and Settings → API tokens are served.
    #[env("API_ENABLED", default = true)]
    pub enabled: bool,
}

pub fn enabled() -> bool {
    laravel::config().section::<ApiConfig>().enabled
}

/// Registers API routes under `/api/v1`, from any module's `api_routes`: each request needs a
/// token for this site, is throttled, and gets its errors as problem details. Handlers check the
/// scope they need with [`guard::require_scope`]; a module declares its scopes with
/// [`scopes::ApiHooks`].
pub fn v1(route: &mut Router, register: impl FnOnce(&mut Router)) {
    route
        .prefix("/v1")
        .middleware((problem::problem_details, guarded()))
        .group(register);
}

/// `Authorization: Bearer cms_…` with a personal access token, throttled per token owner.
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

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/api/docs", docs::show);
            // Like the kernel's account pages, not while staff view the site as this customer.
            route
                .middleware((Authenticate, forbid_while_impersonating, require_verified_email))
                .group(|route| {
                    route.get("/settings/api-tokens", tokens::index);
                    route
                        .post("/settings/api-tokens", tokens::store)
                        .middleware((require_password, Throttle::per_minute(6).bucket("api-tokens")));
                    route.delete("/settings/api-tokens/{personal_access_token}", tokens::destroy);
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
            });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage the API: what it may write, and everyone's tokens")]
    }

    /// Recording when a token was last used isn't a change any page shows.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["personal_access_tokens"]
    }

    /// Their tokens' names, abilities and dates; never the hashes.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let tokens = exported(user).await?;
            Ok((tokens.as_array().is_some_and(|tokens| !tokens.is_empty())).then_some(tokens))
        })
    }

    /// Tells Settings (resources/js/site/settings-nav.ts) whether to list API tokens, and the
    /// admin's navigation whether to list Settings → API.
    fn props(&self, _bundle: Bundle) -> Option<Value> {
        Some(json!({ "enabled": enabled() }))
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
