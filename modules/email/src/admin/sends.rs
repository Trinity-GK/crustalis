//! The sending log: every email sent through a template, newest first, by source, status and date.
//! It names templates and accounts, never addresses.

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use crate::models::{Send, Template};
use cms_kernel::models::User;

pub const STATUSES: [&str; 7] = [
    "queued",
    "sent",
    "failed",
    "suppressed",
    "bounced",
    "soft_bounced",
    "complained",
];

#[laravel::query]
pub struct SendFilters {
    #[default]
    source: String,
    #[default]
    status: String,
    /// `YYYY-MM-DD`, in UTC.
    #[default]
    from: String,
    #[default]
    until: String,
    /// Matched by its hash, as the log keeps it: "did this person get it?" without storing addresses.
    #[default]
    address: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct EmailSendRow {
    #[ts(type = "number")]
    pub id: u64,
    pub source: String,
    pub kind: String,
    pub status: String,
    pub error: Option<String>,
    pub template: Option<String>,
    #[ts(type = "number | null")]
    pub template_id: Option<u64>,
    pub recipient: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
}

pub async fn index(Query(filters): Query<SendFilters>) -> laravel::Result<Page> {
    let mut query = Send::on_site();
    if !filters.source.is_empty() {
        query = query.filter(Send::source.eq(filters.source.as_str()));
    }
    if STATUSES.contains(&filters.status.as_str()) {
        query = query.filter(Send::status.eq(filters.status.as_str()));
    }
    if !filters.address.trim().is_empty() {
        query = query.filter(Send::address_hash.eq(crate::sending::address_hash(&filters.address)));
    }
    if let Some(from) = day(&filters.from) {
        query = query.filter(Send::created_at.ge(from));
    }
    if let Some(until) = day(&filters.until) {
        query = query.filter(Send::created_at.lt(until + 24.hours()));
    }
    let sends = query.order_by(Send::id.desc()).paginate(50).await?.with_query_string();

    let template_ids: Vec<u64> = sends.items().iter().filter_map(|send| send.template_id).collect();
    let templates: BTreeMap<u64, String> = Template::query()
        .filter(Template::id.is_in(template_ids))
        .get()
        .await?
        .into_iter()
        .map(|template| (template.id, template.name))
        .collect();
    let user_ids: Vec<u64> = sends.items().iter().filter_map(|send| send.user_id).collect();
    let users: BTreeMap<u64, String> = User::query()
        .filter(User::id.is_in(user_ids))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, user.name))
        .collect();
    let sends = sends.map(|send| EmailSendRow {
        id: send.id,
        template: send.template_id.and_then(|id| templates.get(&id).cloned()),
        template_id: send.template_id,
        recipient: send.user_id.and_then(|id| users.get(&id).cloned()),
        source: send.source,
        kind: send.kind,
        status: send.status,
        error: send.error,
        created_at: send.created_at,
    });

    let sources: Vec<String> = laravel::db::table("email_sends")
        .filter(laravel::db::col("site_id").eq(cms_kernel::support::sites::current_id()))
        .select(["source"])
        .distinct()
        .pluck("source")
        .await?;

    Ok(inertia::render(
        "admin/email/Sends",
        props! {
            sends,
            sources,
            "week" => week().await?,
            "filters" => json!({ "source": filters.source, "status": filters.status, "from": filters.from, "until": filters.until, "address": filters.address }),
        },
    ))
}

/// Sends on the site in the last 7 days, and how many of them bounced or were marked as spam.
pub async fn week() -> laravel::Result<serde_json::Value> {
    let since = (laravel::now() - 7.days()).timestamp();
    let recent = Send::on_site().filter(Send::created_at.ge(since));
    let sent = recent.clone().filter(Send::status.ne("suppressed")).count().await?;
    let bounced = recent
        .clone()
        .filter(Send::status.is_in(["bounced", "soft_bounced"]))
        .count()
        .await?;
    let complained = recent.filter(Send::status.eq("complained")).count().await?;
    Ok(json!({ "sent": sent, "bounced": bounced, "complained": complained }))
}

fn day(value: &str) -> Option<Timestamp> {
    let date: laravel::time::civil::Date = value.trim().parse().ok()?;
    format!("{date}T00:00:00Z").parse().ok()
}
