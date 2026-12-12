//! The headless API (docs/users-and-security.md): personal access tokens under Settings → API tokens,
//! token-authenticated endpoints under `/api`, and their OpenAPI document and reference page.
//! Off with `API_ENABLED=false`, removed with `npm run module:remove api`.

pub mod docs;
pub mod endpoints;
pub mod guard;
pub mod models;
pub mod tokens;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::event::{Event, listener};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::config::cms::AppRole;
use cms_kernel::events::SignedOutElsewhere;
use cms_kernel::http::handlers::impersonations::forbid_while_impersonating;
use cms_kernel::http::middleware::{require_password, require_verified_email};
use cms_kernel::models::User;
use cms_kernel::modules::{Module, SectionFuture};
use cms_kernel::support::i18n::Bundle;

use crate::guard::ApiTokens;
use crate::models::PersonalAccessToken;

pub static MODULE: Api = Api;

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
    }

    /// `Authorization: Bearer cms_…` with a personal access token, throttled per token owner.
    /// Requests are first throttled per address, so ones with bad tokens (each costing a hash and a
    /// lookup) are limited too.
    fn api_routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_site() {
            route.get("/openapi.json", docs::index);
            route
                .middleware((
                    Throttle::per_minute(120).bucket("api-address"),
                    Authenticate::via::<ApiTokens>(),
                    Throttle::per_minute(60).bucket("api"),
                ))
                .group(|route| {
                    route.get("/me", endpoints::me);
                    route.get("/pages", endpoints::pages);
                });
        }
    }

    /// Their tokens' names, abilities and dates; never the hashes.
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let tokens = exported(user).await?;
            Ok((tokens.as_array().is_some_and(|tokens| !tokens.is_empty())).then_some(tokens))
        })
    }

    /// Tells Settings (resources/js/site/settings-nav.ts) whether to list API tokens.
    fn props(&self, bundle: Bundle) -> Option<Value> {
        match bundle {
            Bundle::Site => Some(json!({ "enabled": enabled() })),
            Bundle::Admin => None,
        }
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
