//! Pages matching what's typed in the admin's command palette (Ctrl+K), as JSON: open to anyone who
//! may see the pages list.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::http::handlers::admin::pages::escape_like;
use crate::models::{Page, PagePolicy, PageStatus, User};

#[laravel::query]
pub struct PageSearch {
    #[default]
    search: String,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct PageHit {
    id: u64,
    title: String,
    status: PageStatus,
    /// Which editor opens it: `page`, or another content type's key.
    content_type: String,
}

const LIMIT: u64 = 8;

pub async fn index(user: Authenticated<User>, Query(query): Query<PageSearch>) -> laravel::Result<Json<Vec<PageHit>>> {
    user.authorize(PagePolicy::view_any, ()).await?;

    let search = query.search.trim();
    let mut pages = Page::on_site().filter(Page::deleted_at.is_null());
    if !search.is_empty() {
        let pattern = format!("%{}%", escape_like(search));
        pages = pages.filter(Page::title.like(pattern.clone()) | Page::slug.like(pattern));
    }

    let hits = pages
        .order_by(Page::updated_at.desc())
        .limit(LIMIT)
        .get()
        .await?
        .into_iter()
        .map(|page| PageHit {
            id: page.id,
            title: page.title,
            status: page.status,
            content_type: page.content_type,
        })
        .collect();

    Ok(Json(hits))
}
