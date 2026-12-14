//! The pages module's answer to [`Module::public_pages`](cms_kernel::modules::Module::public_pages):
//! the home page, every live page that doesn't say `noindex` with its translations, the list page of
//! each content type with live items (unless its module serves the list), and the page of every tag
//! in use.

use cms_kernel::modules::{PublicPage, enabled};
use cms_kernel::support::i18n::trans;

use crate::hooks;
use crate::models::{LocalizedPage, Page, PageTranslation, Tag};
use crate::support::content_types;

/// The most live pages listed, as the sitemap protocol takes 50,000 addresses in all.
const LARGEST: u64 = 10_000;

pub async fn listed() -> laravel::Result<Vec<PublicPage>> {
    let mut listed = Vec::new();
    if !hooks::home_served(&enabled(&laravel::config())) {
        listed.push(PublicPage::new("/", trans("Home page"), "Pages"));
    }

    let pages: Vec<Page> = Page::live()
        .filter(Page::noindex.eq(false))
        .order_by(Page::id)
        .limit(LARGEST)
        .get()
        .await?;
    let ids: Vec<u64> = pages.iter().map(|page| page.id).collect();
    let translations = PageTranslation::query()
        .filter(PageTranslation::page_id.is_in(ids))
        .get()
        .await?;
    let types = content_types::all();
    for page in pages {
        let group = types
            .iter()
            .find(|kind| kind.key == page.content_type.as_str())
            .map_or("Pages", |kind| kind.plural);
        let original = LocalizedPage::original(page.clone());
        let others: Vec<LocalizedPage> = translations
            .iter()
            .filter(|translation| translation.page_id == page.id)
            .map(|translation| LocalizedPage::translated(page.clone(), translation))
            .collect();
        let languages = match others.is_empty() {
            true => Vec::new(),
            false => std::iter::once(&original)
                .chain(&others)
                .map(|version| (version.locale.clone(), version.url.clone()))
                .collect(),
        };
        listed.push(
            PublicPage::new(original.url.clone(), page.title.clone(), group)
                .key(format!("page:{}", page.id))
                .updated_at(page.updated_at)
                .languages(languages),
        );
    }

    // Each type with live items has a list page of its own, like `/blog`, unless the module that
    // adds the type serves that page itself and lists it.
    for kind in types
        .iter()
        .filter(|kind| kind.key != content_types::PAGE.key && !kind.own_list)
    {
        if Page::live().filter(Page::content_type.eq(kind.key)).exists().await? {
            listed.push(
                PublicPage::new(format!("/{}", kind.prefix), trans(kind.plural), "Lists")
                    .key(format!("list:{}", kind.key)),
            );
        }
    }

    for tag in Tag::in_use().order_by(Tag::id).get().await? {
        listed.push(
            PublicPage::new(tag.link().url, tag.name.clone(), "Tags")
                .key(format!("tag:{}", tag.id))
                .updated_at(tag.updated_at),
        );
    }

    Ok(listed)
}
