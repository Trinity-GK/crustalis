//! The moderation queue under Admin → Comments, for staff with `comments.moderate` (the route
//! group checks it): approve, mark as spam, or delete. Approving shows the comment live.

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::{Map, Value, json};
use ts_rs::TS;

use crate::models::{Comment, Status};
use crate::site::publish;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_module_pages::models::Page as CmsPage;

#[laravel::query]
pub struct CommentFilters {
    #[default]
    status: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Moderation {
    #[validate(required)]
    status: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ModeratedComment")]
pub(crate) struct Row {
    #[serde(flatten)]
    comment: Comment,
    html: String,
    page_title: Option<String>,
    page_url: Option<String>,
    /// For a reply: who it answers and the start of what they wrote, so it's moderated in context.
    replying_to: Option<String>,
}

/// Comments on this site's pages: staff moderate one site at a time, like its pages.
pub(crate) fn on_site() -> laravel::db::Builder<Comment> {
    Comment::query().filter(Comment::page_id.is_in(CmsPage::on_site().select_column(CmsPage::id)))
}

/// The comment `id`, or 404 when it's on another site's page.
pub(crate) async fn here(id: u64) -> laravel::Result<Comment> {
    on_site().find(id).await?.ok_or_else(|| laravel::abort(404))
}

/// The comments with the list's status (waiting ones unless it says otherwise); the exports module
/// downloads the same.
pub fn filtered(filters: &CommentFilters) -> laravel::db::Builder<Comment> {
    let status = Status::parse(&filters.status).unwrap_or(Status::Pending);
    on_site().filter(Comment::status.eq(status.as_str()))
}

pub async fn index(Query(filters): Query<CommentFilters>) -> laravel::Result<Page> {
    let status = Status::parse(&filters.status).unwrap_or(Status::Pending);
    let page = filtered(&filters)
        .order_by(Comment::id.desc())
        .paginate(30)
        .await?
        .with_query_string();

    let page_ids: Vec<u64> = page.items().iter().map(|comment| comment.page_id).collect();
    let pages = CmsPage::find_many(page_ids).await?;
    let parents = parents_of(page.items()).await?;
    let comments = page.map(|comment| row(comment, &pages, &parents));
    let counts = counts().await?;

    Ok(inertia::render(
        "admin/comments/Index",
        props! { comments, counts, "filter" => status.as_str() },
    ))
}

/// The comments `comments` reply to.
pub(crate) async fn parents_of(comments: &[Comment]) -> laravel::Result<Vec<Comment>> {
    Comment::find_many(
        comments
            .iter()
            .filter_map(|comment| comment.parent_id)
            .collect::<Vec<_>>(),
    )
    .await
}

/// A comment with the page it's on, found in `pages`, and the comment it replies to, in `parents`.
pub(crate) fn row(comment: Comment, pages: &[CmsPage], parents: &[Comment]) -> Row {
    let on = pages.iter().find(|page| page.id == comment.page_id);
    let replying_to = comment
        .parent_id
        .and_then(|id| parents.iter().find(|parent| parent.id == id))
        .map(|parent| {
            let excerpt: String = parent.body.chars().take(120).collect();
            let more = if parent.body.chars().count() > 120 { "…" } else { "" };
            format!("{}: {excerpt}{more}", parent.name)
        });
    Row {
        replying_to,
        html: comment.view().html,
        page_title: on.map(|page| page.title.clone()),
        page_url: on.filter(|page| page.is_live()).map(|page| {
            format!(
                "{}{}",
                cms_kernel::support::seo::site_base(),
                page.url_in("", page.address())
            )
        }),
        comment,
    }
}

/// How many of this site's comments have each status.
pub(crate) async fn counts() -> laravel::Result<Map<String, Value>> {
    let mut counts = Map::new();
    for status in [Status::Pending, Status::Approved, Status::Spam] {
        let count = on_site().filter(Comment::status.eq(status.as_str())).count().await?;
        counts.insert(status.as_str().to_owned(), json!(count));
    }
    Ok(counts)
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    comment: Comment,
    Valid(input): Valid<Moderation>,
) -> laravel::Result<Redirect> {
    let mut comment = here(comment.id).await?;
    let Some(status) = Status::parse(&input.status) else {
        invalid!(status => "Choose approved, spam or pending.");
    };
    moderate(&user, &mut comment, status).await?;
    let toast = match status {
        Status::Approved => "Comment approved.",
        Status::Spam => "Comment marked as spam.",
        Status::Pending => "Comment held.",
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}

/// Gives `comment` its new status and records who did it. Approving it the first time shows it on
/// the page.
pub(crate) async fn moderate(user: &User, comment: &mut Comment, status: Status) -> laravel::Result<()> {
    let was_approved = comment.has_status(Status::Approved);
    update!(comment {
        status: status.as_str(),
        approved_at: match status {
            Status::Approved => comment.approved_at.or(Some(laravel::now().timestamp())),
            _ => None,
        },
    })
    .await?;

    let (event, description) = match status {
        Status::Approved => ("comment.approved", "Approved a comment by :name"),
        Status::Spam => ("comment.spam", "Marked a comment by :name as spam"),
        Status::Pending => ("comment.held", "Held a comment by :name for moderation"),
    };
    record(user, event, description.replace(":name", &comment.name), comment).await;
    if status == Status::Approved && !was_approved {
        publish(comment).await;
    }
    Ok(())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, comment: Comment) -> laravel::Result<Redirect> {
    remove(&user, here(comment.id).await?).await?;
    inertia::flash("toast", "Comment deleted.")?;

    Ok(Redirect::back())
}

/// Deletes `comment` and records who did it.
pub(crate) async fn remove(user: &User, comment: Comment) -> laravel::Result<()> {
    record(
        user,
        "comment.deleted",
        format!("Deleted a comment by {}", comment.name),
        &comment,
    )
    .await;
    comment.delete().await
}

async fn record(user: &User, event: &'static str, description: String, comment: &Comment) {
    Entry::new(event, description)
        .by(user.id)
        .on("comment", comment.id)
        .with(json!({ "page_id": comment.page_id }))
        .record()
        .await;
}
