use laravel::inertia::{self, Page, props};

use crate::models::{Page as CmsPage, PageStatus};

pub async fn show() -> laravel::Result<Page> {
    let pages = CmsPage::query()
        .filter(CmsPage::status.eq(PageStatus::Published))
        .order_by(CmsPage::published_at.desc())
        .order_by(CmsPage::id.desc())
        .limit(20)
        .get()
        .await?;

    Ok(inertia::render("Home", props! { pages }))
}
