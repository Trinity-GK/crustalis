use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use serde::Serialize;

use crate::events::ContentChanged;
use crate::models::{AuditLog, Media, Page as CmsPage, PageChange, Permission, User};
use crate::support::{analytics, settings};
use ts_rs::TS;

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let activity: Vec<AuditLog> = match user.can_do(Permission::AuditView).await? {
        true => AuditLog::query().order_by(AuditLog::id.desc()).limit(10).get().await?,
        false => {
            AuditLog::query()
                .filter(AuditLog::actor_id.eq(user.id))
                .order_by(AuditLog::id.desc())
                .limit(10)
                .get()
                .await?
        }
    }
    .into_iter()
    .map(AuditLog::translated)
    .collect();

    let can_approve = user.can_do(Permission::PagesPublish).await?;
    let can_see_analytics = user.can_do(Permission::AnalyticsView).await?;

    // Counts and the approval queue update while the overview is open (see `ContentChanged`).
    Ok(inertia::render(
        "admin/Dashboard",
        props! {
            stats => inertia::lazy(stats).live(inertia::on(&ContentChanged {})?),
            activity,
            approvals => inertia::lazy(async move || match can_approve {
                true => approvals().await,
                false => Ok(Vec::new()),
            })
            .live(inertia::on(&ContentChanged {})?),
            analytics => inertia::lazy(async move || analytics(can_see_analytics).await),
        },
    ))
}

/// `None` for staff without `analytics.view`, and while counting is switched off.
async fn analytics(allowed: bool) -> laravel::Result<Option<analytics::AnalyticsSummary>> {
    match allowed && settings::current().await?.analytics {
        true => Ok(Some(analytics::summary().await?)),
        false => Ok(None),
    }
}

async fn stats() -> laravel::Result<serde_json::Value> {
    Ok(json!({
        "users": User::query().count().await?,
        "pages": CmsPage::on_site().filter(CmsPage::deleted_at.is_null()).count().await?,
        "published": CmsPage::live().count().await?,
        "media": Media::query().count().await?,
        "brokenLinks": crate::models::Link::broken().count().await?,
    }))
}

/// A change waiting for a publisher, for the overview's approval queue.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(TS)]
#[ts(export)]
struct Approval {
    page_id: u64,
    page_title: String,
    locale: String,
    author_name: Option<String>,
    #[ts(type = "string")]
    updated_at: laravel::time::Timestamp,
}

async fn approvals() -> laravel::Result<Vec<Approval>> {
    let mut approvals = Vec::new();

    for change in PageChange::query()
        .order_by(PageChange::updated_at)
        .limit(20)
        .get()
        .await?
    {
        let Some(page) = CmsPage::on_site().find(change.page_id).await? else {
            continue;
        };
        let author_name = match change.user_id {
            Some(id) => User::find(id).await?.map(|author| author.name),
            None => None,
        };

        approvals.push(Approval {
            page_id: page.id,
            page_title: page.title,
            locale: change.locale,
            author_name,
            updated_at: change.updated_at,
        });
    }

    Ok(approvals)
}
