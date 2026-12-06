use laravel::inertia::{self, Page, props};
use serde_json::json;

use crate::models::{Page as CmsPage, PageStatus, User};

pub async fn show() -> laravel::Result<Page> {
    let stats = json!({
        "users": User::query().count().await?,
        "pages": CmsPage::query().count().await?,
        "published": CmsPage::query().filter(CmsPage::status.eq(PageStatus::Published)).count().await?,
    });

    Ok(inertia::render("admin/Dashboard", props! { stats }))
}
