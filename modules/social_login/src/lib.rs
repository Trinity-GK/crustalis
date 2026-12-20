//! Signing in and signing up with Google, GitHub or Microsoft (`SOCIAL_PROVIDERS`), offered on the
//! site's and the admin's login pages and the site's sign-up page (`resources/js/*/LoginOption.vue`).
//! Removed with `npm run module:remove social_login`; the `social_accounts` table stays.

pub mod account;
pub mod logins;

use laravel::auth::RedirectIfAuthenticated;
use laravel::config::{Config, Section};
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::models::User;
use cms_kernel::modules::{AccountHooks, Extensions, Module, SectionFuture, Task};
use cms_kernel::support::i18n::Bundle;

pub use account::SocialAccount;

pub static MODULE: SocialLogin = SocialLogin;

pub struct SocialLogin;

#[derive(Debug, Clone, Section)]
pub struct SocialLoginConfig {
    /// The providers people may sign in with, comma separated: `google`, `github`, `microsoft`.
    /// Each also needs its `{PROVIDER}_CLIENT_ID` and `{PROVIDER}_CLIENT_SECRET`.
    #[env("SOCIAL_PROVIDERS", separator = ",")]
    pub providers: Vec<String>,
}

/// The providers offered on the sign-in pages.
pub fn providers() -> Vec<String> {
    offered(&laravel::config())
}

fn offered(config: &Config) -> Vec<String> {
    config
        .section::<SocialLoginConfig>()
        .providers
        .iter()
        .map(|name| name.trim().to_lowercase())
        .filter(|name| ["google", "github", "microsoft"].contains(&name.as_str()))
        .collect()
}

impl Module for SocialLogin {
    fn name(&self) -> &'static str {
        "social_login"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        !offered(config).is_empty()
    }

    fn routes(&self, route: &mut Router, _role: AppRole) {
        route
            .middleware((RedirectIfAuthenticated, Throttle::per_minute(20).bucket("social-login")))
            .group(|route| {
                route.get("/auth/{provider}/redirect", logins::create);
                route.get("/auth/{provider}/callback", logins::show);
            });
    }

    /// The providers for the login pages' buttons (`LoginOption.vue`).
    fn props(&self, _bundle: Bundle) -> Option<serde_json::Value> {
        let providers = providers();
        (!providers.is_empty()).then(|| json!({ "providers": providers }))
    }
}

impl AccountHooks for SocialLogin {
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let accounts: Vec<_> = SocialAccount::query()
                .filter(SocialAccount::user_id.eq(user.id))
                .get()
                .await?
                .into_iter()
                .map(|account| json!({ "provider": account.provider.as_str(), "linked_at": account.created_at }))
                .collect();
            Ok((!accounts.is_empty()).then(|| json!({ "linked_accounts": accounts })))
        })
    }

    /// Whoever made an account with someone else's address may have linked their own accounts to it.
    fn reclaim<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            SocialAccount::query()
                .filter(SocialAccount::user_id.eq(user.id))
                .delete()
                .await?;
            Ok(())
        })
    }
}
