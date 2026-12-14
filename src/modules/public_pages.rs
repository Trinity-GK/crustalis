//! What the site serves to visitors, page by page, as each module knows it
//! ([`Module::public_pages`](super::Module::public_pages)): the pages module's live pages, lists and
//! tags, a contact form, an events list, a module's own docs. Modules only describe their pages;
//! what's done with the list is up to whoever gathers it, such as the sitemap module.

use laravel::time::Timestamp;
use serde::Serialize;

/// One page visitors can open, without signing in.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PublicPage {
    /// What names the page within its module for good, even when its address changes, such as
    /// `page:12`. Staff's choices are kept by it.
    pub key: String,
    /// The address on this site, starting with `/`, such as `/contact`.
    pub path: String,
    /// What staff see in the list.
    pub title: String,
    /// The heading it's listed under, such as "Pages" or "Tags", in English (translated where it's
    /// shown). A module's pages under one heading can be left out together.
    pub group: String,
    /// When its content last changed, if the module knows.
    pub updated_at: Option<Timestamp>,
    /// The page in every language it's in, itself included, as locale and address, when it's in
    /// more than one. Empty for a page in one language.
    pub languages: Vec<(String, String)>,
}

impl PublicPage {
    /// A page at `path`, known by that address, under `group`.
    pub fn new(path: impl Into<String>, title: impl Into<String>, group: impl Into<String>) -> Self {
        let path = path.into();
        Self {
            key: path.clone(),
            path,
            title: title.into(),
            group: group.into(),
            updated_at: None,
            languages: Vec::new(),
        }
    }

    /// Known by `key` rather than its address, so a choice about it outlives a new address.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = key.into();
        self
    }

    pub fn updated_at(mut self, updated_at: Timestamp) -> Self {
        self.updated_at = Some(updated_at);
        self
    }

    pub fn languages(mut self, languages: Vec<(String, String)>) -> Self {
        self.languages = languages;
        self
    }
}

/// Every running module's public pages on the current site, with the module's name, in install
/// order. A page whose address doesn't start with `/` is left out.
pub async fn all() -> laravel::Result<Vec<(&'static str, PublicPage)>> {
    let mut pages = Vec::new();
    for module in super::running() {
        for page in module.public_pages().await? {
            if page.path.starts_with('/') {
                pages.push((module.name(), page));
            }
        }
    }
    Ok(pages)
}

/// What [`Module::public_pages`](super::Module::public_pages) returns.
pub type PublicPagesFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Vec<PublicPage>>> + Send + 'a>>;
