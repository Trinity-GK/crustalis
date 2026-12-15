//! What modules add to a member's public profile ([`Module::profile_section`](super::Module::profile_section)),
//! such as the comments module's latest comments. Each is a titled list of links in plain text, so a
//! module can't put markup on a member's page. The profiles module shows them; a module that adds one
//! doesn't depend on it.

use laravel::time::Timestamp;
use serde::Serialize;
use ts_rs::TS;

use crate::models::User;

/// A module's part of a member's profile.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ProfileSection {
    /// The heading, translated for the visitor.
    pub title: String,
    /// At most ten are shown.
    pub items: Vec<ProfileItem>,
}

/// One entry of a [`ProfileSection`].
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileItem {
    pub title: String,
    /// A path on the site, starting with `/`.
    pub url: String,
    /// Plain text, shortened by whoever shows it.
    pub excerpt: Option<String>,
    #[ts(type = "string | null")]
    pub date: Option<Timestamp>,
}

/// What [`Module::profile_section`](super::Module::profile_section) returns.
pub type ProfileSectionFuture<'a> =
    std::pin::Pin<Box<dyn Future<Output = laravel::Result<Option<ProfileSection>>> + Send + 'a>>;

/// Every running module's section for `user`, with the module's name, in install order. Sections with
/// nothing in them are left out.
pub async fn of(user: &User) -> laravel::Result<Vec<(&'static str, ProfileSection)>> {
    let mut sections = Vec::new();
    for module in super::running() {
        if let Some(mut section) = module.profile_section(user).await? {
            section.items.retain(|item| on_this_site(&item.url));
            section.items.truncate(10);
            if !section.items.is_empty() {
                sections.push((module.name(), section));
            }
        }
    }
    Ok(sections)
}

/// A path on this site. Browsers read `//host` and `/\host` as another site.
fn on_this_site(url: &str) -> bool {
    url.starts_with('/') && !url.starts_with("//") && !url.starts_with("/\\") && !url.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::on_this_site;

    #[test]
    fn sections_link_only_within_the_site() {
        assert!(on_this_site("/pages/about#comment-3"));
        for url in [
            "https://evil.example",
            "//evil.example",
            "/\\evil.example",
            "/\tjavascript:x",
            "javascript:alert(1)",
            "",
        ] {
            assert!(!on_this_site(url), "{url}");
        }
    }
}
