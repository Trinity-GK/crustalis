//! Telling a site's staff that a newer CMS release is out. `cms:check-updates` runs daily
//! (`SCHEDULE_UPDATE_CHECK`, `off` to stop it) and asks the release list at `UPDATE_CHECK_URL` (the
//! CMS's GitHub releases) for the newest one. The request carries nothing about the site but the
//! CMS version in its user agent. The answer is kept in the cache, where Admin → System and the
//! overview read it, and the first time a newer release turns up, staff with `system.manage` get a
//! notice. Bringing a release in is `npm run cms:update` (docs/features/cms-update.md).
//!
//! With the releases come their notes, and from a comparison of this version's tag with the newest
//! one, what they change in the code: Admin → System holds both against the modules this site has
//! (src/support/release_notes.rs). Both requests go to the same release list.

use std::collections::BTreeSet;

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
use crate::support::release_notes::{self, Changes, NewSetting, Note};

const LATEST: &str = "cms:latest-release";
const RELEASES: &str = "cms:newer-releases";
const CHANGES: &str = "cms:release-changes";
const CHECKED: &str = "cms:update-checked-at";
const FAILED: &str = "cms:update-check-error";
const NOTIFIED: &str = "cms:update-notified";

pub const UPDATE_AVAILABLE: &str = "system.update_available";

#[derive(Debug, Clone, Section)]
pub struct UpdatesConfig {
    /// A GitHub releases API address, or anything answering with a list of releases (or one) with
    /// their `tag_name`, `name`, `html_url`, `published_at` and `body`.
    #[env(
        "UPDATE_CHECK_URL",
        default = "https://api.github.com/repos/Trinity-GK/crustalis/releases?per_page=30"
    )]
    pub url: String,
}

/// A release the release list named.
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
    #[serde(default)]
    pub tag: String,
    /// Its opening paragraph, Markdown.
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub notes: Vec<Note>,
    /// Where its notes' relative links (`docs/upgrading.md`) point: the repository at its tag.
    #[serde(default)]
    pub docs_url: String,
}

/// What the releases since this site's version mean for it.
#[derive(Debug, Clone, Default, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct Impact {
    /// Modules this site has that the releases change, with the migrations they add.
    pub modules: Vec<ModuleChange>,
    /// The CMS's core, which every site has, when it changes.
    pub core: Option<ModuleChange>,
    /// Modules new in the releases, which an update doesn't add.
    pub new_modules: Vec<String>,
    /// Modules the releases change that this site doesn't have.
    pub elsewhere: Vec<String>,
    pub settings: Vec<SettingChange>,
    /// Notes saying what an update needs from the site, in the releases' notes that concern it.
    pub upgrade_notes: u32,
    /// The code comparison was read; without it only the notes say what changes.
    pub compared: bool,
    /// The comparison listed every changed file.
    pub complete: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct ModuleChange {
    pub name: String,
    pub files: u32,
    pub migrations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct SettingChange {
    pub name: String,
    pub optional: bool,
    /// This process has it in its environment.
    pub set: bool,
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
    /// Every release newer than this one, newest first, with its notes.
    pub releases: Vec<Release>,
    /// What they change for this site, when one is newer.
    pub impact: Option<Impact>,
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

    let mut releases: Vec<Release> = match available {
        true => cache::get(RELEASES).await?.unwrap_or_default(),
        false => Vec::new(),
    };
    releases.retain(|release| newer(&release.version, current()));
    if releases.is_empty()
        && let Some(latest) = latest.clone().filter(|_| available)
    {
        releases.push(latest);
    }
    let impact = match available {
        true => Some(impact(&mut releases, cache::get(CHANGES).await?)),
        false => None,
    };

    Ok(UpdateStatus {
        current: current().to_owned(),
        latest,
        available,
        major,
        releases,
        impact,
        checked_at: cache::get(CHECKED).await?,
        error: cache::get(FAILED).await?,
    })
}

/// Asks the release list, keeps the answer, and sends the notice the first time a release is newer.
/// A failure is kept too, for Admin → System, and returned.
pub async fn check() -> laravel::Result<UpdateStatus> {
    cache::put(CHECKED, laravel::now().timestamp(), 30.days()).await?;
    match fetch().await {
        Ok(mut releases) => {
            cache::forget(FAILED).await?;
            let mut newest = releases[0].clone();
            releases.retain(|release| newer(&release.version, current()));
            let changes = match releases.is_empty() {
                true => None,
                false => compare(&newest).await,
            };
            let known = known_modules(changes.as_ref());
            read_notes(&mut newest, &known);
            for release in &mut releases {
                read_notes(release, &known);
            }
            cache::put(LATEST, &newest, 30.days()).await?;
            cache::put(RELEASES, &releases, 30.days()).await?;
            match &changes {
                Some(changes) => cache::put(CHANGES, changes, 30.days()).await?,
                None => {
                    cache::forget(CHANGES).await?;
                }
            }
            announce(&newest).await?;
        }
        Err(error) => cache::put(FAILED, error, 30.days()).await?,
    }

    status().await
}

/// The releases on the list, newest first; never empty.
async fn fetch() -> Result<Vec<Release>, String> {
    let url = list_url(&laravel::config().section::<UpdatesConfig>().url);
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
    let mut releases: Vec<Release> = match &body {
        Value::Array(list) => list.iter().filter_map(release).collect(),
        one => release(one).into_iter().collect(),
    };
    releases.sort_by_key(|release| std::cmp::Reverse(parts(&release.version)));
    match releases.is_empty() {
        true => Err("The release list named no release.".to_owned()),
        false => Ok(releases),
    }
}

/// GitHub's "latest release" address, the default before 2.4 and still in older `.env` files, asks
/// for the repository's list instead, so the notes of every release since this one come too.
fn list_url(configured: &str) -> String {
    let url = configured.trim();
    match url.strip_suffix("/releases/latest") {
        Some(repository) if repository.starts_with("https://api.github.com/repos/") => {
            format!("{repository}/releases?per_page=30")
        }
        _ => url.to_owned(),
    }
}

fn release(body: &Value) -> Option<Release> {
    if body["draft"].as_bool() == Some(true) || body["prerelease"].as_bool() == Some(true) {
        return None;
    }
    let tag = body["tag_name"].as_str()?.trim();
    let version = tag.strip_prefix('v').unwrap_or(tag).to_owned();
    parts(&version)?;
    let text = |key: &str| body[key].as_str().map(str::to_owned);

    let url = text("html_url")
        .filter(|url| url.starts_with("https://"))
        .unwrap_or_default();

    Some(Release {
        name: text("name")
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| tag.to_owned()),
        docs_url: url
            .split_once("/releases/tag/")
            .map(|(repository, tag)| format!("{repository}/blob/{tag}/"))
            .unwrap_or_default(),
        url,
        published_at: text("published_at"),
        // Kept as it came until it's read, for the modules the comparison names.
        summary: text("body").unwrap_or_default(),
        notes: Vec::new(),
        tag: tag.to_owned(),
        version,
    })
}

fn read_notes(release: &mut Release, known: &BTreeSet<String>) {
    let (summary, notes) = release_notes::parse(&release.summary, known);
    release.summary = summary;
    release.notes = notes;
}

/// Every module name a note might mean: this site's, and those the releases change.
fn known_modules(changes: Option<&Changes>) -> BTreeSet<String> {
    crate::modules::installed()
        .iter()
        .map(|module| module.name().to_owned())
        .chain(changes.into_iter().flat_map(|changes| changes.parts.keys().cloned()))
        .filter(|name| !name.is_empty())
        .collect()
}

/// What changed in the code from this version's tag to `newest`'s, when the release list is a
/// GitHub repository's: its comparison of the two tags. A version without a tag (a site on unreleased work)
/// or a failed request gives none; the notes still say what changed.
async fn compare(newest: &Release) -> Option<Changes> {
    let list = laravel::config().section::<UpdatesConfig>().url.clone();
    let repository = list.trim().split_once("/releases")?.0;
    // GitHub's API, or GitHub Enterprise's (`https://host/api/v3/repos/…`).
    if !repository.contains("/repos/") || newest.tag.is_empty() {
        return None;
    }
    let base = format!("{repository}/compare/v{}...{}", current(), newest.tag);

    // GitHub lists 300 files a page, up to 3,000.
    let mut files = Vec::new();
    for page in 1..=10 {
        let response = client::get(format!("{base}?per_page=1&page={page}"))
            .header("accept", "application/vnd.github+json")
            .header("user-agent", format!("crustalis/{}", current()))
            .timeout(20.seconds())
            .await
            .ok()?;
        if !response.successful() {
            tracing::warn!(
                status = response.status().as_u16(),
                "the release list refused the comparison"
            );
            return None;
        }
        let body: Value = serde_json::from_str(&response.text()).ok()?;
        let listed = body["files"].as_array()?;
        let full = listed.len() >= 300;
        files.extend(listed.iter().cloned());
        if !full {
            return Some(release_notes::changes(&files, true));
        }
    }

    Some(release_notes::changes(&files, false))
}

/// Holds the releases and their changes against the modules this site has.
fn impact(releases: &mut [Release], changes: Option<Changes>) -> Impact {
    let here = |name: &str| crate::modules::is_installed(name);
    let mut upgrade_notes = 0;
    for note in releases.iter_mut().flat_map(|release| release.notes.iter_mut()) {
        note.here = note.modules.is_empty() || note.modules.iter().any(|name| here(name));
        upgrade_notes += u32::from(note.here && note.upgrade.is_some());
    }

    let mut impact = Impact {
        upgrade_notes,
        ..Impact::default()
    };
    let Some(changes) = changes else { return impact };
    impact.compared = true;
    impact.complete = changes.complete;
    for (name, part) in changes.parts {
        let change = ModuleChange {
            name: name.clone(),
            files: part.files,
            migrations: part.migrations,
        };
        match name.as_str() {
            "" => impact.core = Some(change),
            name if here(name) => impact.modules.push(change),
            _ if part.added => impact.new_modules.push(name),
            _ => impact.elsewhere.push(name),
        }
    }
    impact.settings = changes
        .settings
        .into_iter()
        .map(|NewSetting { name, optional }| SettingChange {
            set: std::env::var_os(&name).is_some(),
            name,
            optional,
        })
        .collect();

    impact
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

/// Whether `candidate` comes after `than` by Semantic Versioning: a release after its own release
/// candidates, so a site on `2.4.0-rc.1` hears of `2.4.0`.
pub fn newer(candidate: &str, than: &str) -> bool {
    let (Some(numbers), Some(than_numbers)) = (parts(candidate), parts(than)) else {
        return false;
    };
    if numbers != than_numbers {
        return numbers > than_numbers;
    }
    match (pre_release(candidate), pre_release(than)) {
        (None, Some(_)) => true,
        (Some(candidate), Some(than)) => later_pre_release(candidate, than),
        _ => false,
    }
}

/// The part after `-`, as in `rc.1`, leaving out build metadata after `+`.
fn pre_release(version: &str) -> Option<&str> {
    let version = version.split('+').next()?;
    version.split_once('-').map(|(_, pre)| pre)
}

fn later_pre_release(candidate: &str, than: &str) -> bool {
    let (mut a, mut b) = (candidate.split('.'), than.split('.'));
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) => {
                return match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x > y,
                    (Ok(_), Err(_)) => false,
                    (Err(_), Ok(_)) => true,
                    (Err(_), Err(_)) => x > y,
                };
            }
            (Some(_), None) => return true,
            _ => return false,
        }
    }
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
    fn a_release_comes_after_its_release_candidates() {
        assert!(newer("2.4.0", "2.4.0-rc.1"));
        assert!(newer("2.4.0-rc.2", "2.4.0-rc.1"));
        assert!(newer("2.4.0-rc.10", "2.4.0-rc.2"));
        assert!(newer("2.4.0-rc.1", "2.4.0-beta.3"));
        assert!(!newer("2.4.0-rc.1", "2.4.0"));
        assert!(!newer("2.4.0-rc.1", "2.4.0-rc.1"));
        assert!(!newer("2.4.0+build.5", "2.4.0"));
    }

    #[test]
    fn the_latest_release_address_asks_for_the_list() {
        assert_eq!(
            list_url("https://api.github.com/repos/Trinity-GK/crustalis/releases/latest "),
            "https://api.github.com/repos/Trinity-GK/crustalis/releases?per_page=30"
        );
        assert_eq!(
            list_url("https://releases.example.com/latest"),
            "https://releases.example.com/latest"
        );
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
        assert_eq!(found.docs_url, "https://github.com/Trinity-GK/crustalis/blob/v1.10.0/");
        assert!(release(&serde_json::json!({ "tag_name": "v1.11.0", "draft": true })).is_none());
        assert!(release(&serde_json::json!({ "tag_name": "latest" })).is_none());
        let unsafe_link =
            release(&serde_json::json!({ "tag_name": "v2.0.0", "html_url": "javascript:alert(1)" })).unwrap();
        assert_eq!(unsafe_link.url, "");
    }
}
