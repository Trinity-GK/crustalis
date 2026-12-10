//! Third-party scripts behind a consent banner, like @nuxt/scripts with a cookie-consent module.
//!
//! Admins list scripts under a category (analytics or marketing). With none active, the site sets no
//! optional cookies and shows no banner. Otherwise the banner asks once per `version` (which changes
//! with the list), the visitor's choice is kept in a first-party cookie and recorded anonymously,
//! and the site's own code adds only the agreed scripts to the page. The content security policy
//! lets them in (`'strict-dynamic'` trusts scripts the nonced app adds) and allows the origins they
//! report to, for active scripts only.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::models::ThirdPartyScript;
use cms_kernel::support::content_cache;

#[derive(Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ConsentScript {
    pub id: u64,
    pub name: String,
    pub url: String,
    pub category: String,
}

/// The active scripts, the version of the list they make, and the origins the policy must allow.
#[derive(Clone, Serialize, Deserialize)]
pub struct ConsentConfig {
    pub version: String,
    pub scripts: Vec<ConsentScript>,
    pub origins: Vec<String>,
}

/// What the site's consent banner needs (the shared `consent` prop).
#[derive(Serialize, TS)]
#[ts(export)]
pub struct SiteConsent {
    pub version: String,
    pub scripts: Vec<ConsentScript>,
}

impl From<ConsentConfig> for SiteConsent {
    fn from(config: ConsentConfig) -> Self {
        Self {
            version: config.version,
            scripts: config.scripts,
        }
    }
}

/// The active scripts, or `None` when there are none (no banner). Cached until the list changes.
pub async fn config() -> laravel::Result<Option<ConsentConfig>> {
    content_cache::remember("consent:scripts", async || {
        let scripts = ThirdPartyScript::on_site()
            .filter(ThirdPartyScript::active.eq(true))
            .order_by(ThirdPartyScript::id)
            .get()
            .await?;

        laravel::Result::Ok(build(&scripts))
    })
    .await
}

fn build(scripts: &[ThirdPartyScript]) -> Option<ConsentConfig> {
    if scripts.is_empty() {
        return None;
    }

    let mut hash = Sha256::new();
    let mut origins = Vec::new();
    for script in scripts {
        hash.update(format!("{}|{}|{}\n", script.id, script.category, script.url));
        origins.extend(origin(&script.url));
        origins.extend(script.connect_origins.split_whitespace().filter_map(origin));
    }
    origins.sort();
    origins.dedup();

    Some(ConsentConfig {
        version: hex::encode(&hash.finalize()[..6]),
        scripts: scripts
            .iter()
            .map(|script| ConsentScript {
                id: script.id,
                name: script.name.clone(),
                url: script.url.clone(),
                category: script.category.clone(),
            })
            .collect(),
        origins,
    })
}

/// `https://host[:port]` of an https URL, or `None`. Only these go into the policy, so a stored
/// value can't add a directive or a wildcard.
pub fn origin(url: &str) -> Option<String> {
    let url = url::Url::parse(url.trim()).ok()?;
    if url.scheme() != "https" {
        return None;
    }
    let host = url.host_str()?;
    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '[' | ']' | ':'))
    {
        return None;
    }

    Some(match url.port() {
        Some(port) => format!("https://{host}:{port}"),
        None => format!("https://{host}"),
    })
}

#[cfg(test)]
mod tests {
    use super::origin;

    #[test]
    fn consent_1_only_plain_https_origins_reach_the_policy() {
        assert_eq!(
            origin("https://stats.example.com/js/script.js"),
            Some("https://stats.example.com".into())
        );
        assert_eq!(
            origin("https://example.com:8443/x"),
            Some("https://example.com:8443".into())
        );
        assert_eq!(origin("http://example.com/x"), None);
        assert_eq!(origin("https://*.example.com"), None);
        assert!(origin("https://example.com; script-src *").is_none_or(|origin| !origin.contains([';', ' ', '*'])));
        assert_eq!(origin("javascript:alert(1)"), None);
    }
}
