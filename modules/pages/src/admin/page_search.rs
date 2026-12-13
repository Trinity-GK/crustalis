//! Pages matching what's typed in the admin's command palette (Ctrl+K) or a reference field's picker,
//! as JSON: open to anyone who may see the pages list.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::models::{Page, PagePolicy, PageStatus};
use cms_kernel::models::User;
use cms_kernel::support::queries::escape_like;

#[laravel::query]
pub struct PageSearch {
    #[default]
    search: String,
    /// Only these content types, comma-separated (a reference field's `types`); any when empty.
    #[default]
    types: String,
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
    let types: Vec<String> = query
        .types
        .split(',')
        .filter(|kind| !kind.is_empty())
        .map(str::to_owned)
        .collect();
    if !types.is_empty() {
        pages = pages.filter(Page::content_type.is_in(types));
    }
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
