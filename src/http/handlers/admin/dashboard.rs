use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use serde::Serialize;

use crate::models::{AuditLog, Media, Page as CmsPage, PageChange, Permission, User};
use ts_rs::TS;

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let live = CmsPage::query().filter(CmsPage::deleted_at.is_null());

    let stats = json!({
        "users": User::query().count().await?,
        "pages": live.clone().count().await?,
        "published": CmsPage::live().count().await?,
        "media": Media::query().count().await?,
    });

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

    let approvals = match user.can_do(Permission::PagesPublish).await? {
        true => approvals().await?,
        false => Vec::new(),
    };

    Ok(inertia::render(
        "admin/Dashboard",
        props! { stats, activity, approvals },
    ))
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
        let Some(page) = CmsPage::find(change.page_id).await? else {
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
