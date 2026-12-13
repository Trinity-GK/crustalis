//! The pages module on the admin overview: its tiles, links from recent activity, and the queue of
//! changes waiting for approval (its `DashboardCard.vue`).

use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::{Page, PageChange, Permission, User};
use cms_kernel::modules::Tile;

pub async fn tiles(user: &User) -> laravel::Result<Vec<Tile>> {
    let may_view = user.can_do(Permission::PagesView).await?;
    Ok(vec![
        Tile {
            label: "Pages",
            value: Page::on_site().filter(Page::deleted_at.is_null()).count().await?,
            icon: "i-lucide-file-text",
            to: may_view.then(|| "/admin/pages".to_owned()),
        },
        Tile {
            label: "Published",
            value: Page::live().count().await?,
            icon: "i-lucide-globe",
            to: may_view.then(|| "/admin/pages?status=published".to_owned()),
        },
    ])
}

/// Audit entries about a page lead to its editor while it's out of the trash.
pub async fn activity_link(subject_type: &str, id: u64) -> laravel::Result<Option<String>> {
    if subject_type != "page" {
        return Ok(None);
    }
    Ok(Page::on_site()
        .filter(Page::deleted_at.is_null())
        .find(id)
        .await?
        .map(|page| page.admin_path()))
}

/// A change waiting for a publisher, for the overview's approval queue.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Approval {
    page_id: u64,
    page_title: String,
    locale: String,
    author_name: Option<String>,
    #[ts(type = "string")]
    updated_at: laravel::time::Timestamp,
}

/// The approval queue, for publishers: `None` for everyone else and when nothing waits.
pub async fn approvals(user: User) -> laravel::Result<Option<serde_json::Value>> {
    if !user.can_do(Permission::PagesPublish).await? {
        return Ok(None);
    }

    let mut approvals = Vec::new();
    for change in PageChange::query()
        .order_by(PageChange::updated_at)
        .limit(20)
        .get()
        .await?
    {
        let Some(page) = Page::on_site().find(change.page_id).await? else {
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

    match approvals.is_empty() {
        true => Ok(None),
        false => Ok(Some(serde_json::to_value(approvals)?)),
    }
}
