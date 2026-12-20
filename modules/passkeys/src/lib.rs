//! Passkeys (WebAuthn): signing in with a key kept on a phone, laptop or security key, offered on
//! the site's and the admin's login pages (`resources/js/*/LoginOption.vue`) and managed under
//! account settings. A passkey proves two factors, so staff may use one instead of an
//! authenticator app (`AccountHooks::key_sign_in`). Off with `PASSKEYS_ENABLED=false`, removed with
//! `npm run module:remove passkeys`.

pub mod challenges;
pub mod logins;
pub mod models;
pub mod registrations;
pub mod settings;
pub mod webauthn;

use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{forbid_while_impersonating, require_password};
use cms_kernel::models::User;
use cms_kernel::modules::{AccountHooks, Extensions, FlagFuture, Module, SectionFuture, Task};
use cms_kernel::support::i18n::Bundle;

pub use models::Passkey;

pub static MODULE: Passkeys = Passkeys;

pub struct Passkeys;

#[derive(Debug, Clone, Section)]
pub struct PasskeysConfig {
    /// Whether people may sign in with a passkey and manage theirs under account settings.
    #[env("PASSKEYS_ENABLED", default = true)]
    pub enabled: bool,
}

impl Module for Passkeys {
    fn name(&self) -> &'static str {
        "passkeys"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<PasskeysConfig>().enabled
    }

    fn routes(&self, route: &mut Router, _role: AppRole) {
        route
            .middleware((
                RedirectIfAuthenticated,
                Throttle::per_minute(20).bucket("passkey-login"),
            ))
            .group(|route| {
                route.post("/login/passkey/options", challenges::store);
                route.post("/login/passkey", logins::store);
            });

        route
            .middleware((
                Authenticate,
                forbid_while_impersonating,
                require_password,
                Throttle::per_minute(10).bucket("passkeys"),
            ))
            .group(|route| {
                route.get("/settings/passkeys", settings::index);
                route.post("/settings/passkeys/options", registrations::store);
                route.post("/settings/passkeys", settings::store);
                route.put("/settings/passkeys/{passkey}", settings::update);
                route.delete("/settings/passkeys/{passkey}", settings::destroy);
            });
    }

    /// Tells the login pages' button (`LoginOption.vue`) to show; browsers only take passkeys for a
    /// domain name, so not on `http://127.0.0.1`.
    fn props(&self, _bundle: Bundle) -> Option<serde_json::Value> {
        webauthn::available().then(|| json!({ "enabled": true }))
    }
}

impl AccountHooks for Passkeys {
    fn key_sign_in<'a>(&'a self, user: &'a User) -> FlagFuture<'a> {
        Box::pin(async move { Passkey::query().filter(Passkey::user_id.eq(user.id)).exists().await })
    }

    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let passkeys: Vec<_> = Passkey::query()
                .filter(Passkey::user_id.eq(user.id))
                .get()
                .await?
                .into_iter()
                .map(|passkey| {
                    json!({ "name": passkey.name, "last_used_at": passkey.last_used_at, "created_at": passkey.created_at })
                })
                .collect();
            Ok((!passkeys.is_empty()).then(|| json!(passkeys)))
        })
    }

    /// Whoever made an account with someone else's address may have added their own passkey to it.
    fn reclaim<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            Passkey::query().filter(Passkey::user_id.eq(user.id)).delete().await?;
            Ok(())
        })
    }
}
