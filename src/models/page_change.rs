use laravel::model::{create, model, update};
use laravel::time::Timestamp;

use crate::models::{Page, PageRevision, PageTranslation};
use ts_rs::TS;

/// Edits to a published page by someone who can't publish. They wait here, one set per page and
/// language, until someone with `pages.publish` approves (applies) or rejects them, so the live page
/// only ever changes with a publisher's say-so.
#[model]
#[derive(TS)]
#[ts(export)]
pub struct PageChange {
    pub id: u64,
    pub page_id: u64,
    /// Empty for the page's original language, otherwise the translation's language.
    pub locale: String,
    pub user_id: Option<u64>,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub body: String,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// Proposed content for one language of a page.
pub struct Proposal<'a> {
    pub title: &'a str,
    pub slug: &'a str,
    pub excerpt: Option<String>,
    pub body: &'a str,
}

/// Why approved changes couldn't be applied.
pub enum Conflict {
    SlugTaken,
}

impl PageChange {
    pub async fn of(page: &Page) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::page_id.eq(page.id))
            .order_by(Self::locale)
            .get()
            .await
    }

    /// Saves a proposal, replacing any earlier one for the same page and language. The replacement
    /// gets a new id rather than being edited in place: an approval names the id the publisher
    /// reviewed, so content changed after they looked can never go live on their click.
    pub async fn propose(page: &Page, locale: &str, user_id: u64, proposal: Proposal<'_>) -> laravel::Result<Self> {
        laravel::db::transaction(async |_| {
            Self::query()
                .filter(Self::page_id.eq(page.id) & Self::locale.eq(locale))
                .delete()
                .await?;

            create!(PageChange {
                page_id: page.id,
                locale,
                user_id: Some(user_id),
                title: proposal.title,
                slug: proposal.slug,
                excerpt: proposal.excerpt,
                body: proposal.body,
            })
            .await
        })
        .await
    }

    pub fn is_original(&self) -> bool {
        self.locale.is_empty()
    }

    /// Puts the changes live, keeping the replaced original as a revision, then forgets them.
    pub async fn apply(self, page: &mut Page, approver_id: u64) -> laravel::Result<Result<(), Conflict>> {
        laravel::db::transaction(async |_| {
            if self.is_original() {
                let taken = Page::on_site()
                    .filter(Page::slug.eq(&self.slug) & Page::id.ne(page.id))
                    .exists()
                    .await?;
                if taken {
                    return Ok(Err(Conflict::SlugTaken));
                }

                PageRevision::snapshot(page, Some(approver_id)).await?;
                update!(page {
                    title: &self.title,
                    slug: &self.slug,
                    excerpt: self.excerpt.clone(),
                    body: &self.body,
                })
                .await?;
            } else {
                let taken = PageTranslation::query()
                    .filter(
                        PageTranslation::site_id.eq(page.site_id)
                            & PageTranslation::locale.eq(&self.locale)
                            & PageTranslation::slug.eq(&self.slug)
                            & PageTranslation::page_id.ne(page.id),
                    )
                    .exists()
                    .await?;
                if taken {
                    return Ok(Err(Conflict::SlugTaken));
                }

                PageTranslation::save(
                    page,
                    &self.locale,
                    &self.title,
                    &self.slug,
                    self.excerpt.clone(),
                    &self.body,
                    Some(approver_id),
                )
                .await?;
            }

            Self::query().filter(Self::id.eq(self.id)).delete().await?;

            Ok(Ok(()))
        })
        .await
    }
}
