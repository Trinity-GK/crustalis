//! The site's menus as visitors see them: labels in their language, page links pointing at the
//! page's current address in that language, and links to pages that aren't live left out. Cached
//! with the content, so a menu edit or any page change refreshes them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::models::{MenuItem, Page, PageTranslation, page_path};
use crate::support::content_cache;
use crate::support::i18n::LocaleConfig;

#[derive(Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SiteMenus {
    pub main: Vec<MenuLink>,
    pub footer: Vec<MenuLink>,
}

#[derive(Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MenuLink {
    pub label: String,
    pub url: String,
    /// Leaves the site (`http(s)` or `mailto`), so it's a plain link rather than an Inertia visit.
    pub external: bool,
    pub new_tab: bool,
}

pub async fn for_site(locale: &str) -> laravel::Result<SiteMenus> {
    let locale = locale.to_owned();

    content_cache::remember(&format!("menus:{locale}"), async move || build(&locale).await).await
}

async fn build(locale: &str) -> laravel::Result<SiteMenus> {
    let items = MenuItem::query()
        .order_by(MenuItem::position.asc())
        .order_by(MenuItem::id.asc())
        .get()
        .await?;

    let page_ids: Vec<u64> = items.iter().filter_map(|item| item.page_id).collect();
    let pages: BTreeMap<u64, Page> = Page::live()
        .filter(Page::id.is_in(page_ids.clone()))
        .get()
        .await?
        .into_iter()
        .map(|page| (page.id, page))
        .collect();

    let original = laravel::config().section::<LocaleConfig>().content_default();
    let translations: BTreeMap<u64, PageTranslation> = match locale == original {
        true => BTreeMap::new(),
        false => PageTranslation::query()
            .filter(PageTranslation::locale.eq(locale) & PageTranslation::page_id.is_in(page_ids))
            .get()
            .await?
            .into_iter()
            .map(|translation| (translation.page_id, translation))
            .collect(),
    };

    let mut menus = SiteMenus::default();
    for item in items {
        let url = match (item.page_id, &item.url) {
            (Some(page_id), _) => match (pages.get(&page_id), translations.get(&page_id)) {
                (Some(_), Some(translation)) => page_path(locale, &translation.slug),
                (Some(page), None) => format!("/pages/{}", page.slug),
                // The page is a draft, trashed or gone: no dead links.
                (None, _) => continue,
            },
            (None, Some(url)) => url.clone(),
            (None, None) => continue,
        };

        let link = MenuLink {
            label: item.label_in(locale),
            external: !url.starts_with('/'),
            new_tab: item.new_tab,
            url,
        };

        match item.menu.as_str() {
            "footer" => menus.footer.push(link),
            _ => menus.main.push(link),
        }
    }

    Ok(menus)
}
