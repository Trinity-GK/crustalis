use laravel::model::{BelongsToMany, model};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::{Page, PageStatus};

/// A topic pages are filed under. Each has a page listing its live pages (`/tags/{slug}`) and a
/// feed.
#[model(hooks)]
pub struct Tag {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub name: String,
    pub slug: String,
    pub created_at: laravel::time::Timestamp,
    pub updated_at: laravel::time::Timestamp,

    #[belongs_to_many]
    pub pages: BelongsToMany<Page>,
}

cms_kernel::site_owned!(Tag);

/// A tag as pages show it: its name and where its list is.
#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export, rename = "PageTag")]
pub struct TagLink {
    pub name: String,
    pub url: String,
}

impl Tag {
    /// Tags that at least one live page carries.
    pub fn in_use() -> laravel::db::Builder<Self> {
        Self::on_site().has_where(
            Self::pages,
            Page::status.eq(PageStatus::Published)
                & Page::deleted_at.is_null()
                & Page::published_at.le(laravel::now().timestamp()),
        )
    }

    pub fn link(&self) -> TagLink {
        TagLink {
            name: self.name.clone(),
            url: format!("/tags/{}", self.slug),
        }
    }
}
