//! Pages with problems, worst first, and the theme's contrast, for staff who can see pages.

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use cms_kernel::support::i18n;
use cms_module_pages::models::Page as CmsPage;

use crate::models::{Finding, Run};
use crate::{contrast, rules};

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "AccessibilityPage")]
pub(crate) struct PageReport {
    id: u64,
    title: String,
    /// Its editor: a post's or another type's is not the page editor.
    edit_url: String,
    problems: Vec<Shown>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "AccessibilityProblem")]
pub(crate) struct Shown {
    rule: String,
    /// `error` or `warning`.
    severity: String,
    /// The language version it's in, such as `ja`.
    locale: String,
    message: String,
    hint: String,
}

pub async fn index() -> laravel::Result<Page> {
    let run = Run::on_site().first().await?;
    let theme = contrast::theme();

    Ok(inertia::render(
        "admin/accessibility/Index",
        props! {
            "pages" => reports().await?,
            "lastChecked" => run.as_ref().map(|run| run.updated_at),
            "checkedPages" => run.as_ref().map_or(0, |run| run.pages),
            "theme" => theme,
            "declaresLanguage" => rules::declares_language(include_str!("../../../../resources/views/site.html")),
        },
    ))
}

/// Every page with problems, the pages with errors first.
pub(crate) async fn reports() -> laravel::Result<Vec<PageReport>> {
    let locale = i18n::current();
    let mut by_page: BTreeMap<u64, Vec<Shown>> = BTreeMap::new();
    for finding in Finding::on_site().order_by(Finding::id).get().await? {
        let params: Map<String, Value> = serde_json::from_str(&finding.params).unwrap_or_default();
        let params: Vec<(&str, &str)> = params
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str().unwrap_or_default()))
            .collect();
        by_page.entry(finding.page_id).or_default().push(Shown {
            message: i18n::translate_with(&locale, &finding.message, &params),
            hint: i18n::translate_with(&locale, &finding.hint, &params),
            rule: finding.rule,
            severity: finding.severity,
            locale: finding.locale,
        });
    }

    let pages = CmsPage::on_site()
        .filter(CmsPage::id.is_in(by_page.keys().copied().collect::<Vec<_>>()))
        .get()
        .await?;
    let mut reports: Vec<PageReport> = pages
        .into_iter()
        .filter_map(|page| {
            Some(PageReport {
                problems: by_page.remove(&page.id)?,
                id: page.id,
                edit_url: page.admin_path(),
                title: page.title,
            })
        })
        .collect();
    let errors = |report: &PageReport| {
        report
            .problems
            .iter()
            .filter(|problem| problem.severity == rules::ERROR)
            .count()
    };
    reports.sort_by(|a, b| errors(b).cmp(&errors(a)).then_with(|| a.title.cmp(&b.title)));
    Ok(reports)
}
