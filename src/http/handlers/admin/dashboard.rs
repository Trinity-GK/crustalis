use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{AuditLog, Media, Page as CmsPage, Permission, User};

pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let live = CmsPage::query().filter(CmsPage::deleted_at.is_null());

    let stats = json!({
        "users": User::query().count().await?,
        "pages": live.clone().count().await?,
        "published": CmsPage::live().count().await?,
        "media": Media::query().count().await?,
    });

    let activity = match user.can_do(Permission::AuditView).await? {
        true => AuditLog::query().order_by(AuditLog::id.desc()).limit(10).get().await?,
        false => {
            AuditLog::query()
                .filter(AuditLog::actor_id.eq(user.id))
                .order_by(AuditLog::id.desc())
                .limit(10)
                .get()
                .await?
        }
    };

    Ok(inertia::render("admin/Dashboard", props! { stats, activity }))
}
