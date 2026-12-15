//! Entries members may report (`Module::reportable`, SUBMIT-7). "Take it down" sends a live entry
//! back to its member, off the site until staff approve it again.

use cms_kernel::models::User;
use cms_kernel::modules::{ReportAction, ReportKind, Reportable, Subject, SubjectFuture, Task};
use cms_kernel::support::i18n::trans;
use cms_module_pages::models::Page as Item;
use cms_module_pages::support::content_types;

use crate::models::Submission;
use crate::{decisions, fields};

pub const ENTRY: &str = "entry";
/// Named `hide` like other modules' actions that take something off the site, so suspending the author
/// from the reports queue takes the entry down too.
pub const TAKE_DOWN: &str = "hide";

const KINDS: &[ReportKind] = &[ReportKind {
    key: ENTRY,
    title: "Member entry",
}];
const ACTIONS: &[ReportAction] = &[ReportAction {
    key: TAKE_DOWN,
    title: "Take the entry down",
}];
/// How much of the body the queue shows.
const EXCERPT: usize = 600;

pub struct Entries;

impl Reportable for Entries {
    fn kinds(&self) -> &'static [ReportKind] {
        KINDS
    }

    /// An entry on this site. Members may report it while it's live.
    fn subject<'a>(&'a self, kind: &'a str, id: u64, reporter: Option<&'a User>) -> SubjectFuture<'a> {
        Box::pin(async move {
            if kind != ENTRY {
                return Ok(None);
            }
            let Some(submission) = Submission::on_site().find(id).await? else {
                return Ok(None);
            };
            let Some(item) = Item::on_site().find(submission.page_id).await? else {
                return Ok(None);
            };
            if reporter.is_some() && !item.is_live() {
                return Ok(None);
            }
            let mut excerpt = item.excerpt.clone().unwrap_or_default();
            excerpt.push_str("\n\n");
            excerpt.extend(fields::plain_text(&item.body).chars().take(EXCERPT));
            Ok(Some(Subject {
                title: format!("{}: {}", trans(content_types::of(&item).singular), item.title),
                excerpt: excerpt.trim().to_owned(),
                url: item.is_live().then(|| item.url_in("", item.address())),
                author_id: Some(submission.user_id),
            }))
        })
    }

    fn actions(&self, _kind: &str) -> &'static [ReportAction] {
        ACTIONS
    }

    fn act<'a>(&'a self, _kind: &'a str, id: u64, action: &'a str, staff: &'a User) -> Task<'a> {
        Box::pin(async move {
            let submission = Submission::on_site()
                .find(id)
                .await?
                .ok_or_else(|| laravel::abort(404))?;
            match action {
                TAKE_DOWN => decisions::send_back(staff, submission, &trans("Taken down after a report.")).await,
                _ => Err(laravel::abort(422)),
            }
        })
    }
}
