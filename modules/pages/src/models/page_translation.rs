use laravel::model::{Draft, Hooks, create, model, update};
use laravel::search::Searchable;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Page, PageStatus};
use ts_rs::TS;

/// What a translation says: its own title, slug, excerpt, body and text fields (as JSON).
pub struct Text<'a> {
    pub title: &'a str,
    pub slug: &'a str,
    pub excerpt: Option<String>,
    pub body: &'a str,
    pub fields: Option<String>,
}

/// A page's content in a language other than the default. Status, publishing and the trash belong
/// to the page, so a translation is live exactly when its page is.
#[model(searchable, hooks)]
#[derive(TS)]
#[ts(export)]
pub struct PageTranslation {
    pub id: u64,
    /// Its page's site; slugs are unique per site and language.
    #[default]
    #[search(filterable)]
    pub site_id: u64,
    #[search(filterable)]
    pub page_id: u64,
    #[search(filterable)]
    pub locale: String,
    #[search(weight = 3)]
    pub title: String,
    pub slug: String,
    /// Like the page's path, with the translated slugs of the parents that have one.
    #[default]
    pub path: String,
    #[search(weight = 2)]
    pub excerpt: Option<String>,
    #[search]
    pub body: String,
    /// The type's text fields in this language, as JSON (`ContentType::check_translation`); the
    /// others are the original's.
    pub fields: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// Searched in the visitor's language; whether the page is live is checked on the results (search
/// filters can't reach the page row).
impl Searchable for PageTranslation {}

impl Hooks for PageTranslation {
    async fn creating(translation: &mut Draft<Self>) -> laravel::Result<()> {
        if translation.get(Self::site_id).is_none_or(|site| *site == 0) {
            let page = translation.get(Self::page_id).copied().unwrap_or_default();
            translation.set(Self::site_id, site_of(page).await?);
        }
        Ok(())
    }
}

/// The site `page_id` belongs to.
pub async fn site_of(page_id: u64) -> laravel::Result<u64> {
    let site: Option<i64> = laravel::db::table("pages")
        .filter(laravel::db::col("id").eq(page_id))
        .value("site_id")
        .await?;

    Ok(site.map_or(cms_kernel::models::DEFAULT_SITE, |site| site as u64))
}

impl PageTranslation {
    /// The address below `/{locale}/pages/`.
    pub fn address(&self) -> &str {
        if self.path.is_empty() { &self.slug } else { &self.path }
    }

    /// Creates or replaces `page`'s translation into `locale`.
    pub async fn save(page: &Page, locale: &str, text: Text<'_>, by: Option<u64>) -> laravel::Result<Self> {
        let Text {
            title,
            slug,
            excerpt,
            body,
            fields,
        } = text;
        let existing = Self::query()
            .filter(Self::page_id.eq(page.id) & Self::locale.eq(locale))
            .first()
            .await?;

        match existing {
            Some(mut translation) => {
                crate::models::PageRevision::snapshot_translation(page, &translation, by).await?;
                update!(translation {
                    title,
                    slug,
                    excerpt,
                    body,
                    fields
                })
                .await?;
                Ok(translation)
            }
            None => {
                create!(PageTranslation {
                    site_id: page.site_id,
                    page_id: page.id,
                    locale,
                    title,
                    slug,
                    excerpt,
                    body,
                    fields,
                })
                .await
            }
        }
    }

    pub async fn of(page: &Page) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::page_id.eq(page.id))
            .order_by(Self::locale)
            .get()
            .await
    }
}

/// A page as a reader sees it in one language: the page with that language's text, and its URL.
/// Visitors get only what the site shows ([`PublicPage`]): never the raw Markdown, which can hold
/// comments and markup the sanitizer strips, nor who wrote it.
#[derive(Clone, Debug, Serialize)]
#[serde(into = "PublicPage")]
pub struct LocalizedPage {
    pub page: Page,
    pub locale: String,
    pub url: String,
}

/// A page as visitors get it, in one language: what the site shows, and its URL.
#[derive(Serialize, TS)]
#[ts(export, rename = "LocalizedPage")]
pub struct PublicPage {
    pub id: u64,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub status: PageStatus,
    #[ts(type = "string | null")]
    pub published_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
    pub locale: String,
    pub url: String,
}

impl From<LocalizedPage> for PublicPage {
    fn from(LocalizedPage { page, locale, url }: LocalizedPage) -> Self {
        Self {
            id: page.id,
            title: page.title,
            slug: page.slug,
            excerpt: page.excerpt,
            status: page.status,
            published_at: page.published_at,
            updated_at: page.updated_at,
            locale,
            url,
        }
    }
}

impl LocalizedPage {
    pub fn original(page: Page) -> Self {
        let locale = cms_kernel::support::i18n::locales().content_default();
        let url = page.url_in(&locale, page.address());

        Self { page, locale, url }
    }

    pub fn translated(mut page: Page, translation: &PageTranslation) -> Self {
        page.title.clone_from(&translation.title);
        page.slug.clone_from(&translation.slug);
        page.path = translation.address().to_owned();
        page.excerpt.clone_from(&translation.excerpt);
        page.body.clone_from(&translation.body);
        page.fields = crate::support::content_types::of(&page).translated_fields(&page, translation);
        // The search title and description are written in the original language; a translation
        // falls back to its own title and excerpt. The share image and noindex carry over.
        page.seo_title = None;
        page.seo_description = None;

        Self {
            url: page.url_in(&translation.locale, translation.address()),
            locale: translation.locale.clone(),
            page,
        }
    }

    /// The page in `locale` when it has that translation, otherwise in its original language.
    pub fn best(page: Page, translations: &[PageTranslation], locale: &str) -> Self {
        match translations.iter().find(|t| t.page_id == page.id && t.locale == locale) {
            Some(translation) => Self::translated(page, translation),
            None => Self::original(page),
        }
    }
}

/// `/pages/{path}` in the default language, `/{locale}/pages/{path}` in the others.
pub fn page_path(locale: &str, path: &str) -> String {
    if locale.is_empty() || locale == cms_kernel::support::i18n::locales().content_default() {
        format!("/pages/{path}")
    } else {
        format!("/{locale}/pages/{path}")
    }
}
