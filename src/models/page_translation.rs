use laravel::model::model;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::Page;
use crate::support::i18n::LocaleConfig;

/// A page's content in a language other than the default. Status, publishing and the trash belong
/// to the page, so a translation is live exactly when its page is.
#[model]
pub struct PageTranslation {
    pub id: u64,
    pub page_id: u64,
    pub locale: String,
    pub title: String,
    pub slug: String,
    pub excerpt: Option<String>,
    pub body: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl PageTranslation {
    pub async fn of(page: &Page) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::page_id.eq(page.id))
            .order_by(Self::locale)
            .get()
            .await
    }
}

/// A page as a reader sees it in one language: the page with that language's text, and its URL.
#[derive(Clone, Debug, Serialize)]
pub struct LocalizedPage {
    #[serde(flatten)]
    pub page: Page,
    pub locale: String,
    pub url: String,
}

impl LocalizedPage {
    pub fn original(page: Page) -> Self {
        let locale = laravel::config().section::<LocaleConfig>().content_default();
        let url = page_path(&locale, &page.slug);

        Self { page, locale, url }
    }

    pub fn translated(mut page: Page, translation: &PageTranslation) -> Self {
        page.title.clone_from(&translation.title);
        page.slug.clone_from(&translation.slug);
        page.excerpt.clone_from(&translation.excerpt);
        page.body.clone_from(&translation.body);

        Self {
            url: page_path(&translation.locale, &translation.slug),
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

/// `/pages/{slug}` in the default language, `/{locale}/pages/{slug}` in the others.
pub fn page_path(locale: &str, slug: &str) -> String {
    if locale == laravel::config().section::<LocaleConfig>().content_default() {
        format!("/pages/{slug}")
    } else {
        format!("/{locale}/pages/{slug}")
    }
}
