use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::models::{Page, PageStatus};
use ts_rs::TS;

pub const KEEP_REVISIONS: u64 = 50;

/// A snapshot of a page as it was before an edit. Restoring one snapshots the current version first,
/// so nothing is ever lost by restoring.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct PageRevision {
    pub id: u64,
    pub page_id: u64,
    pub user_id: Option<u64>,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub body: String,
    pub status: PageStatus,
    #[ts(type = "string")]
    pub created_at: Timestamp,
}

impl PageRevision {
    pub async fn snapshot(page: &Page, user_id: Option<u64>) -> laravel::Result<Self> {
        let revision = create!(PageRevision {
            page_id: page.id,
            user_id,
            title: &page.title,
            slug: &page.slug,
            excerpt: page.excerpt.clone(),
            body: &page.body,
            status: page.status,
            created_at: laravel::now(),
        })
        .await?;

        Self::prune(page.id).await?;

        Ok(revision)
    }

    /// Keeps the newest [`KEEP_REVISIONS`] snapshots of a page.
    async fn prune(page_id: u64) -> laravel::Result<()> {
        let keep: Vec<u64> = PageRevision::query()
            .filter(PageRevision::page_id.eq(page_id))
            .order_by(PageRevision::id.desc())
            .limit(KEEP_REVISIONS)
            .pluck(PageRevision::id)
            .await?;

        if keep.len() as u64 == KEEP_REVISIONS {
            PageRevision::query()
                .filter(PageRevision::page_id.eq(page_id) & !PageRevision::id.is_in(keep))
                .delete()
                .await?;
        }

        Ok(())
    }
}
