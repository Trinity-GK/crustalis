use std::collections::BTreeMap;

use laravel::db::Builder;
use laravel::model::{Changes, Draft, Hooks, model};
use laravel::time::Timestamp;

use cms_kernel::support::sites;

/// The site's menus.
pub const MENUS: [&str; 2] = ["main", "footer"];

/// One link in a site menu. A link to a page follows the page: its current slug, the visitor's
/// language, and it disappears while the page isn't live.
#[model(hooks)]
pub struct MenuItem {
    pub id: u64,
    /// The site whose menus it's in (docs/multi-site.md).
    #[default]
    pub site_id: u64,
    /// `main` (the header) or `footer`.
    pub menu: String,
    #[default]
    pub position: i64,
    pub label: String,
    /// The link this one is listed under, as a submenu; top-level links have none.
    pub parent_id: Option<u64>,
    /// Labels in other languages, as a JSON object like `{"ja": "会社概要"}`.
    pub labels: Option<String>,
    pub page_id: Option<u64>,
    pub url: Option<String>,
    #[default]
    pub new_tab: bool,
    /// An icon shown before the label, from the module's `content_icons`.
    pub icon: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Like pages: created on the current site, never changed or deleted from another.
impl Hooks for MenuItem {
    async fn creating(item: &mut Draft<Self>) -> laravel::Result<()> {
        if item.get(MenuItem::site_id).is_none_or(|site| *site == 0) {
            item.set(MenuItem::site_id, sites::current_id());
        }
        Ok(())
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        sites::ensure_writable(self.site_id)
    }

    async fn deleting(&self) -> laravel::Result<()> {
        sites::ensure_writable(self.site_id)
    }
}

impl MenuItem {
    /// Every menu query starts here: the current site's links only. Never `MenuItem::query()`.
    pub fn on_site() -> Builder<Self> {
        Self::query().filter(Self::site_id.eq(sites::current_id()))
    }

    /// The labels in other languages.
    pub fn translated_labels(&self) -> BTreeMap<String, String> {
        self.labels
            .as_deref()
            .and_then(|json| serde_json::from_str(json).ok())
            .unwrap_or_default()
    }

    /// The label in `locale`, falling back to the default label.
    pub fn label_in(&self, locale: &str) -> String {
        self.translated_labels()
            .remove(locale)
            .filter(|label| !label.trim().is_empty())
            .unwrap_or_else(|| self.label.clone())
    }

    /// A menu's items, in order.
    pub async fn of(menu: &str) -> laravel::Result<Vec<Self>> {
        Self::query()
            .filter(Self::menu.eq(menu))
            .order_by(Self::position.asc())
            .order_by(Self::id.asc())
            .get()
            .await
    }
}

/// Whether `url` is safe to put in a menu: a path on this site, or an `http(s)` or `mailto` link.
/// Anything else, like `javascript:` or a protocol-relative `//evil.example`, is refused.
pub fn is_safe_url(url: &str) -> bool {
    let url = url.trim();

    if url.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }

    (url.starts_with('/') && !url.starts_with("//") && !url.starts_with("/\\"))
        || ["https://", "http://", "mailto:"]
            .iter()
            .any(|scheme| url.len() > scheme.len() && url.to_ascii_lowercase().starts_with(scheme))
}

#[cfg(test)]
mod tests {
    use super::is_safe_url;

    #[test]
    fn only_paths_and_web_or_mail_links_are_allowed() {
        for url in [
            "/",
            "/pages/about",
            "https://example.com",
            "http://example.com/x",
            "mailto:hi@example.com",
        ] {
            assert!(is_safe_url(url), "{url}");
        }
        for url in [
            "javascript:alert(1)",
            "JAVASCRIPT:alert(1)",
            "//evil.example",
            "/\\evil.example",
            "data:text/html,x",
            "about",
            "https://",
            "/a b",
            "",
        ] {
            assert!(!is_safe_url(url), "{url}");
        }
    }
}
