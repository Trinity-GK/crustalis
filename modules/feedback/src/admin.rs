//! Admin → Feedback: the pages people found least helpful, with what they wrote, and each live
//! poll's results, for staff who can see pages.

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use serde::Serialize;
use ts_rs::TS;

use cms_module_pages::models::Page as CmsPage;

use crate::models::{Answer, Results, Vote};
use crate::polls::{self, Poll};

/// How many comments each page shows.
const COMMENTS: usize = 20;

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub(crate) struct HelpfulPage {
    id: u64,
    title: String,
    edit_url: String,
    helpful: u64,
    not_helpful: u64,
    /// The newest answers with a comment.
    comments: Vec<Answer>,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub(crate) struct PollReport {
    page_id: u64,
    page_title: String,
    edit_url: String,
    poll: Poll,
    results: Results,
}

pub async fn index() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/feedback/Index",
        props! {
            "pages" => helpful_pages().await?,
            "polls" => poll_reports().await?,
        },
    ))
}

/// Pages with answers, the least helpful share first, then the most answered.
async fn helpful_pages() -> laravel::Result<Vec<HelpfulPage>> {
    let mut by_page: BTreeMap<u64, Vec<Answer>> = BTreeMap::new();
    for answer in Answer::on_site().order_by(Answer::id.desc()).get().await? {
        by_page.entry(answer.page_id).or_default().push(answer);
    }
    let pages = CmsPage::on_site()
        .filter(CmsPage::id.is_in(by_page.keys().copied().collect::<Vec<_>>()))
        .get()
        .await?;

    let mut reports: Vec<HelpfulPage> = pages
        .into_iter()
        .filter_map(|page| {
            let answers = by_page.remove(&page.id)?;
            let helpful = answers.iter().filter(|answer| answer.helpful).count() as u64;
            Some(HelpfulPage {
                id: page.id,
                edit_url: page.admin_path(),
                title: page.title,
                not_helpful: answers.len() as u64 - helpful,
                helpful,
                comments: answers
                    .into_iter()
                    .filter(|answer| answer.comment.is_some())
                    .take(COMMENTS)
                    .collect(),
            })
        })
        .collect();
    let share = |page: &HelpfulPage| page.helpful as f64 / (page.helpful + page.not_helpful).max(1) as f64;
    reports.sort_by(|a, b| {
        share(a)
            .total_cmp(&share(b))
            .then_with(|| (b.helpful + b.not_helpful).cmp(&(a.helpful + a.not_helpful)))
    });
    Ok(reports)
}

/// Every poll in a live page, with its results.
async fn poll_reports() -> laravel::Result<Vec<PollReport>> {
    let mut reports = Vec::new();
    for page in CmsPage::live()
        .filter(CmsPage::body.contains("```poll"))
        .order_by(CmsPage::title)
        .get()
        .await?
    {
        for poll in polls::in_body(&page.body) {
            let votes = Vote::on_site()
                .filter(Vote::page_id.eq(page.id) & Vote::poll.eq(poll.key.as_str()))
                .get()
                .await?;
            reports.push(PollReport {
                page_id: page.id,
                page_title: page.title.clone(),
                edit_url: page.admin_path(),
                results: Results::of(&votes, poll.choices.len()),
                poll,
            });
        }
    }
    Ok(reports)
}
