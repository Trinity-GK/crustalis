//! Runs the rules (`rules`) on every live page and its translations as the site renders their
//! bodies, and keeps what they find. `accessibility:check` checks every site on a schedule, *Check
//! now* queues a check of one site, and saving a page checks that page again.

use laravel::config::Section;
use laravel::model::{create, update};
use laravel::queue::{Queueable, job};
use serde_json::{Map, Value};

use cms_kernel::support::sites;
use cms_module_media::support::responsive_images;
use cms_module_pages::models::{LocalizedPage, Page, PageTranslation};
use cms_module_pages::support::markdown;

use crate::models::{Finding, Run};
use crate::rules;

#[derive(Debug, Clone, Section)]
pub struct AccessibilityConfig {
    /// Whether pages are checked and Admin → Accessibility is served.
    #[env("ACCESSIBILITY_ENABLED", default = true)]
    pub enabled: bool,
    /// When `accessibility:check` runs (cron, UTC); `off` stops it.
    #[env("SCHEDULE_ACCESSIBILITY", default = "30 4 * * *")]
    pub schedule: String,
}

pub fn enabled() -> bool {
    laravel::config().section::<AccessibilityConfig>().enabled
}

/// What one run found on a site.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub pages: u64,
    pub problems: u64,
}

/// Checks one site; queued by *Check now*.
#[derive(Queueable)]
pub struct CheckPages {
    pub site: u64,
}

#[job(tries = 1, timeout = 30.minutes())]
impl CheckPages {
    async fn handle(self) -> laravel::Result<()> {
        sites::enter(self.site);
        check_all().await.map(|_| ())
    }
}

/// Checks each site in turn; returns the pages checked and the problems found, in all.
pub async fn check_every_site() -> laravel::Result<Outcome> {
    let mut total = Outcome::default();
    for site in sites::ids().await? {
        sites::enter(site);
        let outcome = check_all().await?;
        total.pages += outcome.pages;
        total.problems += outcome.problems;
    }
    sites::leave();
    Ok(total)
}

/// Checks the current site's live pages, replacing what the last run found.
pub async fn check_all() -> laravel::Result<Outcome> {
    Finding::on_site().delete().await?;
    let mut outcome = Outcome::default();
    for page in Page::live().get().await? {
        outcome.problems += check_page(&page).await?;
        outcome.pages += 1;
    }

    let counts = (
        i64::try_from(outcome.pages).unwrap_or(i64::MAX),
        i64::try_from(outcome.problems).unwrap_or(i64::MAX),
    );
    match Run::on_site().first().await? {
        Some(mut run) => update!(run {
            pages: counts.0,
            problems: counts.1,
            updated_at: laravel::now().timestamp()
        })
        .await
        .map(|_| ())?,
        None => create!(Run {
            pages: counts.0,
            problems: counts.1
        })
        .await
        .map(|_| ())?,
    }
    Ok(outcome)
}

/// Checks one page in each of its languages, replacing what was found on it before; a page that
/// isn't live keeps nothing. Returns the problems found.
pub async fn check_page(page: &Page) -> laravel::Result<u64> {
    Finding::query().filter(Finding::page_id.eq(page.id)).delete().await?;
    if !page.is_live() {
        return Ok(0);
    }

    let mut versions = vec![(LocalizedPage::original(page.clone()).locale, page.body.clone())];
    for translation in PageTranslation::of(page).await? {
        versions.push((translation.locale, translation.body));
    }

    let mut found = 0;
    for (locale, body) in versions {
        let html = responsive_images::enhance(&markdown::to_safe_html(&body)).await?;
        for problem in rules::check(&html) {
            let params: Map<String, Value> = problem
                .params
                .iter()
                .map(|(name, value)| ((*name).to_owned(), Value::from(value.as_str())))
                .collect();
            create!(Finding {
                site_id: page.site_id,
                page_id: page.id,
                locale: locale.as_str(),
                rule: problem.rule,
                severity: problem.severity,
                message: problem.message,
                hint: problem.hint,
                params: Value::Object(params).to_string(),
            })
            .await?;
            found += 1;
        }
    }
    Ok(found)
}
