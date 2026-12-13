//! The pages module on the admin overview: its tiles, links from recent activity, and the queue of
//! changes waiting for approval (its `DashboardCard.vue`).

use serde::Serialize;
use ts_rs::TS;

use crate::models::{Page, PageChange};
use crate::support::content_types::{self, Action};
use cms_kernel::models::User;
use cms_kernel::modules::Tile;
use serde_json::{Value, json};

pub async fn tiles(user: &User) -> laravel::Result<Vec<Tile>> {
    let may_view = user.can_do(crate::permissions::PAGES_VIEW).await?;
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
    if !user.can_do(crate::permissions::PAGES_PUBLISH).await? {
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

/// The content types `user` may see, with how many items each has, their fields and what `user`
/// may do with them, for the AI assistants' `site_overview`.
pub async fn site_overview(user: &User) -> laravel::Result<Option<Value>> {
    let mut types = Vec::new();
    for kind in content_types::all() {
        if !kind.allows(user, Action::View).await? {
            continue;
        }
        let items = Page::on_site()
            .filter(Page::content_type.eq(kind.key) & Page::deleted_at.is_null())
            .count()
            .await?;
        types.push(json!({
            "key": kind.key,
            "name": kind.plural,
            "items": items,
            // Each with its kind and limits (`max`, `options`, `types`), so the assistant sends values that fit.
            "fields": kind.fields,
            "you_may": {
                "create": kind.allows(user, Action::Create).await?,
                "edit": kind.allows(user, Action::Edit).await?,
                "publish": kind.allows(user, Action::Publish).await?,
                "delete": kind.allows(user, Action::Delete).await?,
            },
        }));
    }

    Ok(Some(json!({ "content_types": types })))
}
