//! Telling a site's staff that a newer CMS release is out. `cms:check-updates` runs daily
//! (`SCHEDULE_UPDATE_CHECK`, `off` to stop it) and asks the release list at `UPDATE_CHECK_URL` (the
//! CMS's GitHub releases) for the newest one. The request carries nothing about the site but the
//! CMS version in its user agent. The answer is kept in the cache, where Admin → System and the
//! overview read it, and the first time a newer release turns up, staff with `system.manage` get a
//! notice. Bringing a release in is `npm run cms:update` (docs/features/cms-update.md).

use laravel::cache;
use laravel::config::Section;
use laravel::http::client;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::models::Permission;
use crate::notices::{self, Audience, Notice};

const LATEST: &str = "cms:latest-release";
const CHECKED: &str = "cms:update-checked-at";
const FAILED: &str = "cms:update-check-error";
const NOTIFIED: &str = "cms:update-notified";

pub const UPDATE_AVAILABLE: &str = "system.update_available";

#[derive(Debug, Clone, Section)]
pub struct UpdatesConfig {
    /// A GitHub "latest release" API address, or anything answering with its `tag_name`,
    /// `name`, `html_url` and `published_at`.
    #[env(
        "UPDATE_CHECK_URL",
        default = "https://api.github.com/repos/Trinity-GK/crustalis/releases/latest"
    )]
    pub url: String,
}

/// The newest release the release list named.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    /// Without the tag's `v`, such as `1.9.0`.
    pub version: String,
    pub name: String,
    /// Its release notes.
    pub url: String,
    pub published_at: Option<String>,
}

/// What Admin → System and the overview show.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current: String,
    pub latest: Option<Release>,
    /// The latest release is newer than this one.
    pub available: bool,
    /// It's a new major version, whose upgrade notes may need changes first.
    pub major: bool,
    #[ts(type = "string | null")]
    pub checked_at: Option<Timestamp>,
    /// Why the last check failed, when it did.
    pub error: Option<String>,
}

pub fn current() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// What the last check found.
pub async fn status() -> laravel::Result<UpdateStatus> {
    let latest: Option<Release> = cache::get(LATEST).await?;
    let available = latest
        .as_ref()
        .is_some_and(|release| newer(&release.version, current()));
    let major = available
        && latest
            .as_ref()
            .and_then(|release| parts(&release.version))
            .map(|(major, ..)| major)
            > parts(current()).map(|(major, ..)| major);

    Ok(UpdateStatus {
        current: current().to_owned(),
        latest,
        available,
        major,
        checked_at: cache::get(CHECKED).await?,
        error: cache::get(FAILED).await?,
    })
}

/// Asks the release list, keeps the answer, and sends the notice the first time a release is newer.
/// A failure is kept too, for Admin → System, and returned.
pub async fn check() -> laravel::Result<UpdateStatus> {
    cache::put(CHECKED, laravel::now().timestamp(), 30.days()).await?;
    match fetch().await {
        Ok(release) => {
            cache::forget(FAILED).await?;
            cache::put(LATEST, &release, 30.days()).await?;
            announce(&release).await?;
        }
        Err(error) => cache::put(FAILED, error, 30.days()).await?,
    }

    status().await
}

async fn fetch() -> Result<Release, String> {
    let url = laravel::config().section::<UpdatesConfig>().url.trim().to_owned();
    let response = client::get(url)
        .header("accept", "application/vnd.github+json")
        .header("user-agent", format!("crustalis/{}", current()))
        .timeout(10.seconds())
        .await
        .map_err(|_| "The release list didn't answer.".to_owned())?;
    // Fixed wording, so the admin can translate it; the status code is in the scheduler's log.
    if !response.successful() {
        tracing::warn!(
            status = response.status().as_u16(),
            "the release list refused the update check"
        );
        return Err("The release list answered with an error.".to_owned());
    }
    let body: Value =
        serde_json::from_str(&response.text()).map_err(|_| "The release list sent something unexpected.".to_owned())?;
    release(&body).ok_or_else(|| "The release list named no release.".to_owned())
}

fn release(body: &Value) -> Option<Release> {
    let tag = body["tag_name"].as_str()?.trim();
    let version = tag.strip_prefix('v').unwrap_or(tag).to_owned();
    parts(&version)?;
    let text = |key: &str| body[key].as_str().map(str::to_owned);

    Some(Release {
        name: text("name")
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| tag.to_owned()),
        url: text("html_url")
            .filter(|url| url.starts_with("https://"))
            .unwrap_or_default(),
        published_at: text("published_at"),
        version,
    })
}

/// Once per release: the cache remembers the last one announced.
async fn announce(release: &Release) -> laravel::Result<()> {
    if !newer(&release.version, current()) {
        return Ok(());
    }
    let told: Option<String> = cache::get(NOTIFIED).await?;
    if told.as_deref() == Some(release.version.as_str()) {
        return Ok(());
    }
    cache::put(NOTIFIED, &release.version, 365.days()).await?;

    notices::send(
        Notice::new(
            UPDATE_AVAILABLE,
            Audience::Permission(Permission::SystemManage),
            "Crustalis :version is out. This site runs :current.",
        )
        .with("version", &release.version)
        .with("current", current())
        .link("/admin/system"),
    )
    .await;

    Ok(())
}

/// `major.minor.patch`, ignoring a pre-release or build suffix.
fn parts(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut numbers = core.split('.').map(|part| part.parse::<u64>().ok());
    Some((numbers.next()??, numbers.next()??, numbers.next()??))
}

pub fn newer(candidate: &str, than: &str) -> bool {
    matches!((parts(candidate), parts(than)), (Some(candidate), Some(than)) if candidate > than)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_by_number() {
        assert!(newer("1.10.0", "1.9.0"));
        assert!(newer("2.0.0", "1.99.99"));
        assert!(!newer("1.9.0", "1.9.0"));
        assert!(!newer("1.8.3", "1.9.0"));
        assert!(!newer("nonsense", "1.9.0"));
        assert!(newer("1.9.1-rc.1", "1.9.0"));
    }

    #[test]
    fn a_release_is_read_from_the_github_answer() {
        let body = serde_json::json!({
            "tag_name": "v1.10.0",
            "name": "1.10.0: Updates",
            "html_url": "https://github.com/Trinity-GK/crustalis/releases/tag/v1.10.0",
            "published_at": "2026-12-20T10:00:00Z",
        });
        let found = release(&body).unwrap();
        assert_eq!(found.version, "1.10.0");
        assert_eq!(found.name, "1.10.0: Updates");
        assert!(release(&serde_json::json!({ "tag_name": "latest" })).is_none());
        let unsafe_link =
            release(&serde_json::json!({ "tag_name": "v2.0.0", "html_url": "javascript:alert(1)" })).unwrap();
        assert_eq!(unsafe_link.url, "");
    }
}
