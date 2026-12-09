//! The moderation queue under Admin → Comments, for staff with `comments.moderate` (the route
//! group checks it): approve, mark as spam, or delete. Approving shows the comment live.

use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use crate::models::{Comment, Status};
use crate::site::publish;
use cms_kernel::models::{Page as CmsPage, User};
use cms_kernel::support::audit::Entry;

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
struct Row {
    #[serde(flatten)]
    comment: Comment,
    html: String,
    page_title: Option<String>,
    page_url: Option<String>,
}

/// Comments on this site's pages: staff moderate one site at a time, like its pages.
fn on_site() -> laravel::db::Builder<Comment> {
    Comment::query().filter(Comment::page_id.is_in(CmsPage::on_site().select_column(CmsPage::id)))
}

/// A comment from the route, or 404 when it's on another site's page.
async fn here(comment: Comment) -> laravel::Result<Comment> {
    on_site().find(comment.id).await?.ok_or_else(|| laravel::abort(404))
}

pub async fn index(Query(filters): Query<CommentFilters>) -> laravel::Result<Page> {
    let status = Status::parse(&filters.status).unwrap_or(Status::Pending);
    let page = on_site()
        .filter(Comment::status.eq(status.as_str()))
        .order_by(Comment::id.desc())
        .paginate(30)
        .await?
        .with_query_string();

    let page_ids: Vec<u64> = page.items().iter().map(|comment| comment.page_id).collect();
    let pages = CmsPage::find_many(page_ids).await?;
    let comments = page.map(|comment| {
        let on = pages.iter().find(|page| page.id == comment.page_id);
        Row {
            html: comment.view().html,
            page_title: on.map(|page| page.title.clone()),
            page_url: on
                .filter(|page| page.is_live())
                .map(|page| page.url_in("", page.address())),
            comment,
        }
    });

    let mut counts = serde_json::Map::new();
    for status in [Status::Pending, Status::Approved, Status::Spam] {
        let count = on_site().filter(Comment::status.eq(status.as_str())).count().await?;
        counts.insert(status.as_str().to_owned(), json!(count));
    }

    Ok(inertia::render(
        "admin/comments/Index",
        props! { comments, counts, "filter" => status.as_str() },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    comment: Comment,
    Valid(input): Valid<Moderation>,
) -> laravel::Result<Redirect> {
    let mut comment = here(comment).await?;
    let Some(status) = Status::parse(&input.status) else {
        invalid!(status => "Choose approved, spam or pending.");
    };
    let was_approved = comment.has_status(Status::Approved);
    update!(comment {
        status: status.as_str(),
        approved_at: match status {
            Status::Approved => comment.approved_at.or(Some(laravel::now().timestamp())),
            _ => None,
        },
    })
    .await?;

    let (event, description, toast) = match status {
        Status::Approved => ("comment.approved", "Approved a comment by :name", "Comment approved."),
        Status::Spam => (
            "comment.spam",
            "Marked a comment by :name as spam",
            "Comment marked as spam.",
        ),
        Status::Pending => (
            "comment.held",
            "Held a comment by :name for moderation",
            "Comment held.",
        ),
    };
    record(&user, event, description.replace(":name", &comment.name), &comment).await;
    if status == Status::Approved && !was_approved {
        publish(&comment).await;
    }
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, comment: Comment) -> laravel::Result<Redirect> {
    let comment = here(comment).await?;
    record(
        &user,
        "comment.deleted",
        format!("Deleted a comment by {}", comment.name),
        &comment,
    )
    .await;
    comment.delete().await?;
    inertia::flash("toast", "Comment deleted.")?;

    Ok(Redirect::back())
}

async fn record(user: &User, event: &'static str, description: String, comment: &Comment) {
    Entry::new(event, description)
        .by(user.id)
        .on("comment", comment.id)
        .with(json!({ "page_id": comment.page_id }))
        .record()
        .await;
}
