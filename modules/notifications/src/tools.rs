//! The assistant's view of the connected person's own notifications (Admin → Notifications).

use laravel::db;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::delivery;
use crate::models::Notification;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "notifications_list",
        title: "Read your notifications",
        description: "Your own notifications, newest first, as the bell in the admin shows them: changes waiting for your review, new comments, form submissions and the like, with the admin page each points to. Use it to see what needs your attention.",
        input: r#"{"type":"object","properties":{"unread_only":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":100}}}"#,
        effect: Effect::Read,
        permission: None,
        run: list,
    },
    Tool {
        name: "notifications_mark_read",
        title: "Mark notifications as read",
        description: "Marks some of your notifications as read (by id from notifications_list), or all of them when no ids are given.",
        input: r#"{"type":"object","properties":{"ids":{"type":"array","items":{"type":"integer"},"maxItems":100}}}"#,
        effect: Effect::Write,
        permission: None,
        run: mark_read,
    },
];

#[derive(Deserialize)]
struct Filters {
    #[serde(default)]
    unread_only: bool,
    limit: Option<u64>,
}

#[derive(Deserialize)]
struct Ids {
    ids: Option<Vec<u64>>,
}

fn list(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Filters = args(input)?;
        let locale = delivery::locale_of(user);
        let mut query = Notification::query().filter(Notification::user_id.eq(user.id));
        if filters.unread_only {
            query = query.filter(Notification::read_at.is_null());
        }
        let notifications: Vec<_> = query
            .order_by(Notification::id.desc())
            .limit(limit(filters.limit))
            .get()
            .await?
            .iter()
            .map(|notification| notification.view(&locale))
            .collect();
        Ok(json!({ "unread": delivery::unread(user.id).await?, "notifications": notifications }))
    })
}

fn mark_read(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Ids { ids } = args(input)?;
        let mut query = db::table("notifications")
            .filter(db::col("user_id").eq(user.id))
            .filter(db::col("read_at").is_null());
        if let Some(ids) = ids {
            query = query.filter(db::col("id").is_in(ids));
        }
        let marked = query
            .update(db::values! { read_at: laravel::now().timestamp() })
            .await?;
        delivery::changed(user.id).await?;
        Ok(json!({ "marked_read": marked, "unread": delivery::unread(user.id).await? }))
    })
}
