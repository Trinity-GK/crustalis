use laravel::model::{create, model};
use laravel::time::Timestamp;

use crate::models::{Page, PageTranslation};

/// A slug a page (or one of its translations) used to have. Old links and search results keep
/// working: a request for the old address gets a permanent redirect to where the page is now.
#[model]
pub struct PageRedirect {
    pub id: u64,
    /// Its page's site: an old address only redirects on the site it was on.
    pub site_id: u64,
    pub page_id: u64,
    /// Empty for the page's original language, otherwise the translation's language.
    pub locale: String,
    pub slug: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PageRedirect {
    /// Remembers that `page_id` moved from `old` to `new` in `locale` (empty for the original). The
    /// page's own redirect away from `new` is dropped, since it lives there again; another page's
    /// redirect from `new` stays, so a draft taking a live page's old address can't break its links.
    pub async fn remember(site_id: u64, page_id: u64, locale: &str, old: &str, new: &str) -> laravel::Result<()> {
        Self::query()
            .filter(
                Self::site_id.eq(site_id)
                    & Self::locale.eq(locale)
                    & (Self::slug.eq(old) | (Self::slug.eq(new) & Self::page_id.eq(page_id))),
            )
            .delete()
            .await?;

        let slug = old;

        create!(PageRedirect {
            site_id,
            page_id,
            locale,
            slug
        })
        .await?;

        Ok(())
    }

    /// Where an old address points now: the page's current path, for live pages only (a draft or
    /// trashed page stays a 404, so redirects never reveal unpublished content).
    pub async fn target(locale: &str, slug: &str) -> laravel::Result<Option<String>> {
        let here = cms_kernel::support::sites::current_id();
        let Some(redirect) =
            Self::first_where(Self::site_id.eq(here) & Self::locale.eq(locale) & Self::slug.eq(slug)).await?
        else {
            return Ok(None);
        };

        let Some(page) = Page::live().filter(Page::id.eq(redirect.page_id)).first().await? else {
            return Ok(None);
        };

        if locale.is_empty() {
            return Ok(Some(page.url_in("", page.address())));
        }

        let translation =
            PageTranslation::first_where(PageTranslation::page_id.eq(page.id) & PageTranslation::locale.eq(locale))
                .await?;

        Ok(translation.map(|translation| page.url_in(locale, translation.address())))
    }
}
