//! Browser notifications (Web Push), like Laravel's web push channel or OneSignal: staff get their
//! notices in the browser, as a Browser column next to email and chat in their notification
//! choices, and visitors can ask for new posts, all of them or those with chosen tags, from a
//! button. Pushes are encrypted and signed here (VAPID) and sent from the queue in batches; a
//! browser its push service no longer knows is removed. Off with `WEB_PUSH_ENABLED=false`, removed
//! with `npm run module:remove web_push`.

pub mod listeners;
pub mod models;
pub mod push;
pub mod subscriptions;

use laravel::auth::Authenticate;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::db;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, Check, Extensions, Module, SectionFuture, Setting, Task};
use cms_kernel::support::i18n::Bundle;
use cms_kernel::support::sites::Scoped;

use crate::models::Subscription;

pub static MODULE: WebPush = WebPush;

pub struct WebPush;

/// Staff change these under Admin → Settings → Browser notifications.
const SETTINGS: &[Setting] = &[Setting::toggle("posts", "Offer new posts to visitors")
    .default("1")
    .help("A button at the foot of the site lets visitors ask for new posts, all of them or by tag.")];

#[derive(Debug, Clone, Section)]
pub struct WebPushConfig {
    #[env("WEB_PUSH_ENABLED", default = true)]
    pub enabled: bool,
    /// The VAPID key pair, URL-safe base64 as `web-push:keys` prints it.
    #[env("WEB_PUSH_PUBLIC_KEY", default = "")]
    pub public_key: String,
    #[env("WEB_PUSH_PRIVATE_KEY", default = "")]
    pub private_key: String,
    /// Where push services can reach the site's owner; the site's address when empty.
    #[env("WEB_PUSH_CONTACT", default = "")]
    pub contact: String,
}

pub fn enabled() -> bool {
    laravel::config().section::<WebPushConfig>().enabled
}

impl Module for WebPush {
    fn name(&self) -> &'static str {
        "web_push"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<WebPushConfig>().enabled
    }

    /// Visitors' subscriptions to notifications.
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["web_push_subscriptions"]
    }

    fn site_scoped(&self) -> &'static [Scoped] {
        &[Scoped::Site("web_push_subscription", "web_push_subscriptions")]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        // The admin may answer on its own address, which needs the worker too.
        route.get("/web-push/worker.js", subscriptions::worker);
        if role.serves_site() {
            route.get("/web-push/tags", subscriptions::tags);
            route
                .post("/web-push/subscriptions", subscriptions::store)
                .middleware(Throttle::per_minute(10).bucket("web-push"));
            route
                .delete("/web-push/subscriptions", subscriptions::destroy)
                .middleware(Throttle::per_minute(10).bucket("web-push"));
        }
        if role.serves_admin() {
            route
                .prefix("/admin/web-push")
                .middleware((
                    Authenticate,
                    cms_kernel::http::middleware::require_permission(Permission::AdminAccess),
                ))
                .group(|route| {
                    route.post("/subscription", subscriptions::store_mine);
                    route.delete("/subscription", subscriptions::destroy_mine);
                });
        }
    }

    fn settings(&self) -> &'static [Setting] {
        SETTINGS
    }

    fn checks(&self, config: &Config) -> Vec<Check> {
        let push = config.section::<WebPushConfig>();
        if push.public_key.is_empty() && push.private_key.is_empty() {
            return vec![Check::warning(
                "Browser notifications are off until WEB_PUSH_PUBLIC_KEY and WEB_PUSH_PRIVATE_KEY are set: make a pair with `laravel web-push:keys`",
            )];
        }
        match push::Keys::configured() {
            Some(_) => Vec::new(),
            None => vec![Check::error(
                "WEB_PUSH_PUBLIC_KEY and WEB_PUSH_PRIVATE_KEY aren't a pair: make a new one with `laravel web-push:keys`",
            )],
        }
    }

    /// The public key the browser subscribes with, once the keys are set; and on the site whether
    /// new posts are offered.
    fn shared_props<'a>(&'a self, bundle: Bundle, _locale: &'a str) -> SectionFuture<'a> {
        Box::pin(async move {
            let Some(keys) = push::Keys::configured() else {
                return Ok(None);
            };
            Ok(Some(match bundle {
                Bundle::Admin => json!({ "key": keys.public }),
                Bundle::Site => {
                    let settings = cms_kernel::modules::settings::of("web_push".to_owned()).await?;
                    json!({ "key": keys.public, "posts": settings.toggle("posts") })
                }
            }))
        })
    }
}

impl AccountHooks for WebPush {
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let browsers: Vec<_> = Subscription::query()
                .filter(Subscription::user_id.eq(user.id))
                .order_by(Subscription::id.asc())
                .get()
                .await?
                .into_iter()
                .map(|subscription| {
                    json!({
                        "push_service": subscription.endpoint.parse::<http::Uri>().ok().and_then(|uri| uri.host().map(str::to_owned)),
                        "since": subscription.created_at.to_string(),
                        "last_sent_at": subscription.last_sent_at.map(|at| at.to_string()),
                    })
                })
                .collect();

            Ok((!browsers.is_empty()).then(|| json!({ "browsers": browsers })))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            db::table("web_push_subscriptions")
                .filter(db::col("user_id").eq(user.id))
                .delete()
                .await?;
            Ok(())
        })
    }
}

/// Prints a new VAPID key pair for `WEB_PUSH_PUBLIC_KEY` and `WEB_PUSH_PRIVATE_KEY`. Changing the
/// pair ends every subscription: browsers have to switch notifications on again.
#[command("web-push:keys")]
pub async fn keys(console: &mut Console) -> laravel::Result<()> {
    let (public, private) = push::Keys::generate();
    console.line(format!("WEB_PUSH_PUBLIC_KEY={public}"));
    console.line(format!("WEB_PUSH_PRIVATE_KEY={private}"));

    Ok(())
}
