//! Comments members may report (`Module::reportable`), resolved with the moderation queue's own
//! actions: hiding marks a comment as spam, removing deletes it.

use cms_kernel::models::User;
use cms_kernel::modules::reportable::HIDE;
use cms_kernel::modules::{ReportAction, ReportKind, Reportable, Subject, SubjectFuture, Task};
use cms_kernel::support::i18n::trans;
use cms_module_pages::models::Page;

use crate::admin::{here, moderate, on_site, remove};
use crate::models::Status;

pub const COMMENT: &str = "comment";
const REMOVE: &str = "remove";

const KINDS: &[ReportKind] = &[ReportKind {
    key: COMMENT,
    title: "Comment",
}];
const ACTIONS: &[ReportAction] = &[
    ReportAction {
        key: HIDE,
        title: "Hide it (mark as spam)",
    },
    ReportAction {
        key: REMOVE,
        title: "Delete it",
    },
];

pub struct Comments;

impl Reportable for Comments {
    fn kinds(&self) -> &'static [ReportKind] {
        KINDS
    }

    /// A comment on this site. Members may report it while it's approved and its page is live.
    fn subject<'a>(&'a self, kind: &'a str, id: u64, reporter: Option<&'a User>) -> SubjectFuture<'a> {
        Box::pin(async move {
            if kind != COMMENT {
                return Ok(None);
            }
            let Some(comment) = on_site().find(id).await? else {
                return Ok(None);
            };
            let page = Page::on_site().find(comment.page_id).await?;
            let live = page.as_ref().is_some_and(|page| page.is_live());
            if reporter.is_some() && !(live && comment.has_status(Status::Approved)) {
                return Ok(None);
            }
            let title = trans("Comment by :name on “:title”")
                .replace(":name", &comment.name)
                .replace(":title", page.as_ref().map_or("", |page| page.title.as_str()));
            Ok(Some(Subject {
                title,
                excerpt: comment.body.clone(),
                url: page
                    .filter(|_| live)
                    .map(|page| format!("{}#comment-{}", page.url_in("", page.address()), comment.id)),
                author_id: comment.user_id,
            }))
        })
    }

    fn actions(&self, _kind: &str) -> &'static [ReportAction] {
        ACTIONS
    }

    fn act<'a>(&'a self, _kind: &'a str, id: u64, action: &'a str, staff: &'a User) -> Task<'a> {
        Box::pin(async move {
            let mut comment = here(id).await?;
            match action {
                HIDE => moderate(staff, &mut comment, Status::Spam).await,
                REMOVE => remove(staff, comment).await,
                _ => Err(laravel::abort(422)),
            }
        })
    }
}
