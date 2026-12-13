use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use serde::Serialize;
use std::collections::BTreeMap;

use crate::events::ContentChanged;
use crate::models::{AuditLog, Media, Page as CmsPage, PageChange, Permission, User};
use ts_rs::TS;

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let activity: Vec<AuditLog> = match user.can_do(Permission::AuditView).await? {
        true => {
            AuditLog::on_site()
                .order_by(AuditLog::id.desc())
                .limit(10)
                .get()
                .await?
        }
        false => {
            AuditLog::on_site()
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

    let links = activity_links(&activity, &user).await?;
    let can_approve = user.can_do(Permission::PagesPublish).await?;
    // Only those who look after the installation hear about releases; nobody else can act on one.
    let update = match user.can_do_everywhere(Permission::SystemManage).await? {
        true => Some(crate::support::updates::status().await?).filter(|status| status.available),
        false => None,
    };
    let viewer: User = (*user).clone();

    // Counts and the approval queue update while the overview is open (see `ContentChanged`).
    Ok(inertia::render(
        "admin/Dashboard",
        props! {
            stats => inertia::lazy(stats).live(inertia::on(&ContentChanged {})?),
            activity,
            "activityLinks" => links,
            update,
            approvals => inertia::lazy(async move || match can_approve {
                true => approvals().await,
                false => Ok(Vec::new()),
            })
            .live(inertia::on(&ContentChanged {})?),
            // Cards installed modules add (`Module::dashboard`), by module name.
            cards => inertia::lazy(async move || crate::modules::dashboard_cards(&viewer).await),
        },
    ))
}

/// Where each activity row leads, by log id: the page, user or role it's about, when that still
/// exists and the viewer may open it.
async fn activity_links(activity: &[AuditLog], user: &User) -> laravel::Result<BTreeMap<u64, String>> {
    let manages_users = user.can_do(Permission::UsersManage).await?;
    let manages_roles = user.can_do(Permission::RolesManage).await?;
    let mut links = BTreeMap::new();

    for entry in activity {
        let (Some(kind), Some(id)) = (entry.subject_type.as_deref(), entry.subject_id) else {
            continue;
        };
        let link = match kind {
            "page" => CmsPage::on_site()
                .filter(CmsPage::deleted_at.is_null())
                .find(id as u64)
                .await?
                .map(|page| page.admin_path()),
            "user" if manages_users => Some(format!("/admin/users/{id}/edit")),
            "role" if manages_roles => Some(format!("/admin/roles/{id}/edit")),
            "media" | "media_folder" => Some("/admin/media".to_owned()),
            _ => None,
        };
        if let Some(link) = link {
            links.insert(entry.id, link);
        }
    }

    Ok(links)
}

async fn stats() -> laravel::Result<serde_json::Value> {
    Ok(json!({
        "users": User::query().count().await?,
        "pages": CmsPage::on_site().filter(CmsPage::deleted_at.is_null()).count().await?,
        "published": CmsPage::live().count().await?,
        "media": Media::in_library().count().await?,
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
