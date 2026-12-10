use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::models::{Page, PageStatus, PageTranslation};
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
    /// Empty for the original page, otherwise the translation's language.
    #[default]
    pub locale: String,
    pub user_id: Option<u64>,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub body: String,
    pub status: PageStatus,
    /// The type's own fields (a translation's: its translated ones) as JSON, `{}` when empty;
    /// `None` in revisions from before fields were kept.
    pub fields: Option<String>,
    /// The module page fields as `page_fields::stored` keeps them; `None` for translations and
    /// older revisions.
    pub module_fields: Option<String>,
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
            fields: Some(page.fields.clone().unwrap_or_else(|| "{}".to_owned())),
            module_fields: Some(crate::modules::page_fields::stored(page.id).await?),
            created_at: laravel::now(),
        })
        .await?;

        Self::prune(page.id, "").await?;

        Ok(revision)
    }

    /// Snapshots a translation before it's replaced. Its status is the page's, which translations
    /// follow.
    pub async fn snapshot_translation(
        page: &Page,
        translation: &PageTranslation,
        user_id: Option<u64>,
    ) -> laravel::Result<Self> {
        let revision = create!(PageRevision {
            page_id: page.id,
            locale: &translation.locale,
            user_id,
            title: &translation.title,
            slug: &translation.slug,
            excerpt: translation.excerpt.clone(),
            body: &translation.body,
            status: page.status,
            fields: Some(translation.fields.clone().unwrap_or_else(|| "{}".to_owned())),
            created_at: laravel::now(),
        })
        .await?;

        Self::prune(page.id, &translation.locale).await?;

        Ok(revision)
    }

    /// The newest revisions of the original page (`locale` empty) or of one translation.
    pub async fn latest(page_id: u64, locale: &str, limit: u64) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::page_id.eq(page_id) & Self::locale.eq(locale))
            .order_by(Self::id.desc())
            .limit(limit)
            .get()
            .await
    }

    /// Keeps the newest [`KEEP_REVISIONS`] snapshots of a page, or of one of its translations.
    async fn prune(page_id: u64, locale: &str) -> laravel::Result<()> {
        let keep: Vec<u64> = PageRevision::query()
            .filter(PageRevision::page_id.eq(page_id) & PageRevision::locale.eq(locale))
            .order_by(PageRevision::id.desc())
            .limit(KEEP_REVISIONS)
            .pluck(PageRevision::id)
            .await?;

        if keep.len() as u64 == KEEP_REVISIONS {
            PageRevision::query()
                .filter(
                    PageRevision::page_id.eq(page_id) & PageRevision::locale.eq(locale) & !PageRevision::id.is_in(keep),
                )
                .delete()
                .await?;
        }

        Ok(())
    }
}
