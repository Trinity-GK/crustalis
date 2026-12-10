//! What the bell in the admin's header shows: the unread count and the latest few.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;

use crate::delivery;
use crate::models::{Notification, NotificationView};

#[derive(Serialize, TS)]
#[ts(export)]
pub struct NotificationSummary {
    pub unread: u64,
    pub latest: Vec<NotificationView>,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<NotificationSummary>> {
    let locale = delivery::locale_of(&user);
    let latest = Notification::query()
        .filter(Notification::user_id.eq(user.id))
        .order_by(Notification::id.desc())
        .limit(8)
        .get()
        .await?
        .iter()
        .map(|notification| notification.view(&locale))
        .collect();

    Ok(Json(NotificationSummary {
        unread: delivery::unread(user.id).await?,
        latest,
    }))
}
