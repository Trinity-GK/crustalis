use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::notices::{self, Channel};

use crate::delivery;
use crate::models::{Notification, NotificationHook};

/// One kind of notice in the choices table: whether it comes in the app and by email.
#[derive(Serialize, TS)]
#[ts(export, rename = "NotificationKindChoice")]
pub struct KindChoice {
    pub key: &'static str,
    pub label: &'static str,
    pub in_app: bool,
    pub mail: bool,
    pub chat: bool,
    /// By browser notification, offered while the web_push module is on.
    pub push: bool,
    /// By text message, offered once the sms module has checked their number.
    pub sms: bool,
    /// Channels that can't be switched off (security notices email always).
    pub required: Vec<&'static str>,
    /// The sending module emails this kind itself, still as chosen here.
    pub own_mail: bool,
}

/// Someone's chat address as their page shows it: the host, never the secret address.
#[derive(Serialize, TS)]
#[ts(export, rename = "NotificationHookView")]
pub struct HookView {
    pub host: String,
    pub last_status: Option<String>,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let locale = delivery::locale_of(&user);
    let notifications = Notification::query()
        .filter(Notification::user_id.eq(user.id))
        .order_by(Notification::id.desc())
        .paginate(30)
        .await?
        .with_query_string()
        .map(|notification| notification.view(&locale));
    let unread = delivery::unread(user.id).await?;
    let choices = choices(&user).await?;
    let digest = delivery::wants_digest(&user).await?;
    let hook = NotificationHook::of(user.id).await?.map(|hook| HookView {
        host: hook.host,
        last_status: hook.last_status,
    });

    Ok(inertia::render(
        "admin/notifications/Index",
        props! { notifications, unread, choices, digest, hook },
    ))
}

/// Opens a notification: marks it read and goes where it points.
pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let mut notification = mine(&user, id).await?;
    let url = notification.url.clone();
    if notification.read_at.is_none() {
        update!(notification {
            read_at: Some(laravel::now().timestamp())
        })
        .await?;
        delivery::changed(user.id).await?;
    }

    // Only paths inside the admin (or the site): a stored URL never sends anyone elsewhere.
    Ok(match url.filter(|url| url.starts_with('/') && !url.starts_with("//")) {
        Some(url) => Redirect::to(url),
        None => Redirect::to("/admin/notifications"),
    })
}

/// `user`'s notification `id`; anyone else's is a 404.
pub(crate) async fn mine(user: &User, id: u64) -> laravel::Result<Notification> {
    Notification::query()
        .filter(Notification::user_id.eq(user.id))
        .find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))
}

/// Every kind with `user`'s current choice on each channel.
pub async fn choices(user: &User) -> laravel::Result<Vec<KindChoice>> {
    let mut rows = Vec::new();
    for kind in notices::kinds() {
        rows.push(KindChoice {
            key: kind.key,
            label: kind.label,
            in_app: notices::wants(user, kind.key, Channel::InApp).await?,
            mail: notices::wants(user, kind.key, Channel::Mail).await?,
            chat: notices::wants(user, kind.key, Channel::Chat).await?,
            push: notices::wants(user, kind.key, Channel::Push).await?,
            sms: notices::wants(user, kind.key, Channel::Sms).await?,
            required: kind.required.iter().map(|channel| channel.key()).collect(),
            own_mail: kind.own_mail,
        });
    }

    Ok(rows)
}
