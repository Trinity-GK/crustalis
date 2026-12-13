//! Broken (and moved) links in published pages, with the pages to fix, for roles that see all pages.
//! `link_checks` runs the check on demand; `links:check` runs it daily.

use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use serde::Serialize;
use ts_rs::TS;

use cms_module_pages::models::Page as CmsPage;

use crate::models::Link;

/// A link that needs attention, with the pages it's in.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub(crate) struct LinkReport {
    link: Link,
    pages: Vec<LinkedPage>,
}

#[derive(Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LinkedPage {
    id: u64,
    title: String,
    /// Its editor: a post's or another type's is not the page editor.
    edit_url: String,
}

pub async fn index() -> laravel::Result<Page> {
    let reports = reports().await?;
    let checked = Link::on_site().count().await?;
    let last_checked = Link::on_site().max::<laravel::time::Timestamp>("checked_at").await?;

    Ok(inertia::render(
        "admin/links/Index",
        props! {
            "reports" => reports,
            "checked" => checked,
            "lastChecked" => last_checked,
        },
    ))
}

/// Up to 500 broken and moved links, each with this site's pages that contain it.
pub(crate) async fn reports() -> laravel::Result<Vec<LinkReport>> {
    let mut reports = Vec::new();

    for link in Link::on_site()
        .filter(Link::status.is_in(["broken", "redirected"]))
        .order_by(Link::status)
        .order_by(Link::url)
        .limit(500)
        .get()
        .await?
    {
        let ids: Vec<u64> = db::table("link_pages")
            .filter(col("link_id").eq(link.id))
            .pluck("page_id")
            .await?;
        let pages = CmsPage::on_site()
            .filter(CmsPage::id.is_in(ids))
            .order_by(CmsPage::title)
            .get()
            .await?
            .into_iter()
            .map(|page| LinkedPage {
                id: page.id,
                edit_url: page.admin_path(),
                title: page.title,
            })
            .collect();

        reports.push(LinkReport { link, pages });
    }

    Ok(reports)
}
