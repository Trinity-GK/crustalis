//! Notifications (docs/notifications.md): what the kernel and modules send as notices
//! (`cms_kernel::notices`) reaches people here. Staff get them in the admin, under a bell that
//! updates live and on Admin → Notifications, and anyone gets them by email; each person chooses per
//! kind and channel, except for security notices, which always email. Off with
//! `NOTIFICATIONS_ENABLED=false`, removed with `npm run module:remove notifications`.

pub mod admin;
pub mod chat;
pub mod delivery;
pub mod models;
pub mod tools;

use laravel::auth::Authenticate;
use laravel::broadcast::Channels;
use laravel::config::{Config, Section};
use laravel::console::{Console, command};
use laravel::db;
use laravel::http::middleware::Throttle;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use serde_json::json;

use cms_kernel::config::cms::AppRole;
use cms_kernel::config::schedule::ScheduleConfig;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::models::{Permission, User};
use cms_kernel::modules::{AccountHooks, ChoiceFuture, Extensions, Module, SectionFuture, Task};
use cms_kernel::notices::Channel;
use cms_kernel::routes::channels::is_staff;
use cms_kernel::support::i18n::Bundle;

use crate::models::{DigestItem, Notification, NotificationChoice};

pub static MODULE: Notifications = Notifications;

pub struct Notifications;

#[derive(Debug, Clone, Section)]
pub struct NotificationsConfig {
    /// Whether notices are delivered and Admin → Notifications is served.
    #[env("NOTIFICATIONS_ENABLED", default = true)]
    pub enabled: bool,

    /// Read notifications are deleted after this many days (unread ones after a year).
    #[env("NOTIFICATIONS_KEEP_DAYS", default = 90)]
    pub keep_days: u32,

    /// When the daily digest goes to people who chose one (cron, in the app's time zone); `off` to
    /// stop sending it.
    #[env("NOTIFICATIONS_DIGEST_AT", default = "0 8 * * *")]
    pub digest_at: String,
}

/// Someone's choice of one email a day instead of one per notice, kept as a choice row of this
/// made-up kind on the mail channel.
pub const DIGEST: &str = "digest";

pub fn enabled() -> bool {
    laravel::config().section::<NotificationsConfig>().enabled
}

impl Module for Notifications {
    fn name(&self) -> &'static str {
        "notifications"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn AccountHooks>(self);
    }

    fn tools(&self) -> &'static [cms_kernel::tools::Tool] {
        tools::TOOLS
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<NotificationsConfig>().enabled
    }

    /// People's own notifications, never on a cached page (they're signed in).
    fn traffic_tables(&self) -> &'static [&'static str] {
        &["notification_digest_items", "notifications"]
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            // Each person's own notifications: anyone who may open the admin.
            route
                .prefix("/admin/notifications")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::notifications::index);
                    route.get("/summary", admin::notification_summary::show);
                    route.post("/read", admin::notification_reads::store);
                    route.put("/choices", admin::notification_choices::update);
                    route
                        .put("/hook", admin::notification_hooks::update)
                        .middleware(Throttle::per_minute(10).bucket("notification-hooks"));
                    route.delete("/hook", admin::notification_hooks::destroy);
                    route.get("/{notification}", admin::notifications::show);
                });
        }
    }

    fn channels(&self, channels: &mut Channels) {
        channels.private("notifications.{user}", own_channel);
    }

    /// Whether the admin shows the bell and the sidebar entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }

    fn notice_choice<'a>(&'a self, user: &'a User, kind: &'static str, channel: Channel) -> ChoiceFuture<'a> {
        Box::pin(async move {
            Ok(NotificationChoice::query()
                .filter(NotificationChoice::user_id.eq(user.id))
                .filter(NotificationChoice::kind.eq(kind))
                .filter(NotificationChoice::channel.eq(channel.key()))
                .first()
                .await?
                .map(|choice| choice.enabled))
        })
    }
}

impl AccountHooks for Notifications {
    fn personal_data<'a>(&'a self, user: &'a User) -> SectionFuture<'a> {
        Box::pin(async move {
            let locale = delivery::locale_of(user);
            let notifications: Vec<_> = Notification::query()
                .filter(Notification::user_id.eq(user.id))
                .order_by(Notification::id.asc())
                .get()
                .await?
                .iter()
                .map(|notification| notification.view(&locale))
                .collect();
            let choices: Vec<_> = NotificationChoice::query()
                .filter(NotificationChoice::user_id.eq(user.id))
                .get()
                .await?
                .into_iter()
                .map(|choice| json!({ "kind": choice.kind, "channel": choice.channel, "enabled": choice.enabled }))
                .collect();

            Ok((!notifications.is_empty() || !choices.is_empty())
                .then(|| json!({ "notifications": notifications, "choices": choices })))
        })
    }

    fn forget<'a>(&'a self, user: &'a User) -> Task<'a> {
        Box::pin(async move {
            for table in [
                "notifications",
                "notification_choices",
                "notification_digest_items",
                "notification_hooks",
            ] {
                db::table(table).filter(db::col("user_id").eq(user.id)).delete().await?;
            }
            Ok(())
        })
    }
}

/// Each person hears only their own bell.
async fn own_channel(Params(owner): Params<u64>, user: Authenticated<User>) -> laravel::Result<bool> {
    Ok(owner == user.id && is_staff(&user).await?)
}

/// Deletes read notifications older than `NOTIFICATIONS_KEEP_DAYS`, and unread ones older than a
/// year (scheduled with the kernel's `cms:prune`, at `SCHEDULE_PRUNE`).
#[command("notifications:prune")]
pub async fn prune(console: &mut Console) -> laravel::Result<()> {
    let keep_days = laravel::config().section::<NotificationsConfig>().keep_days;
    let read = Notification::query()
        .filter(Notification::read_at.is_not_null())
        .filter(Notification::created_at.lt(laravel::now().minus(i64::from(keep_days).days()).timestamp()))
        .delete()
        .await?;
    let unread = Notification::query()
        .filter(Notification::created_at.lt(laravel::now().minus(365_i64.days()).timestamp()))
        .delete()
        .await?;

    // Left waiting when the digest is switched off (`NOTIFICATIONS_DIGEST_AT=off`).
    DigestItem::query()
        .filter(DigestItem::created_at.lt(laravel::now().minus(30_i64.days()).timestamp()))
        .delete()
        .await?;

    console.info(format!("Deleted {} old notification(s).", read + unread));

    Ok(())
}

/// Sends each person who chose a daily digest one email with what came in since the last one.
#[command("notifications:digest")]
pub async fn digest(console: &mut Console) -> laravel::Result<()> {
    let sent = delivery::send_digests().await?;
    console.info(format!("Sent {sent} digest(s)."));

    Ok(())
}

#[schedule::tasks]
fn schedule(schedule: &mut Schedule, config: &Config) {
    if let Some(expression) = ScheduleConfig::when(&config.section::<NotificationsConfig>().digest_at) {
        schedule
            .command("notifications:digest")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
    let times = config.section::<ScheduleConfig>();
    if let Some(expression) = ScheduleConfig::when(&times.prune) {
        schedule
            .command("notifications:prune")
            .cron(expression)
            .on_one_runner()
            .without_overlapping();
    }
}
