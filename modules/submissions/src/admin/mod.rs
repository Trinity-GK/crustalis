//! Admin → Submissions: staff with `submissions.manage` see members' entries, waiting ones first,
//! and approve or send back each (SUBMIT-6). `types` opens content types to members.

pub mod decisions;
pub mod types;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::i18n;
use cms_kernel::support::seo;
use cms_module_pages::models::Page as Item;
use cms_module_pages::support::content_types::{self, Action};
use cms_module_pages::support::markdown;
use cms_module_pages::support::shown::{self, ShownField};

use crate::models::{State, Submission};

#[laravel::query]
pub struct Filters {
    /// `waiting` (the default), `live`, `returned`, `draft` or `all`.
    #[default]
    state: String,
}

/// An entry in the queue.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "QueuedSubmission")]
pub struct Row {
    pub id: u64,
    pub title: String,
    pub kind: String,
    pub member: String,
    pub state: State,
    #[ts(type = "string | null")]
    pub sent_at: Option<Timestamp>,
}

/// An entry as staff review it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "ReviewedSubmission")]
pub struct Reviewed {
    pub id: u64,
    pub title: String,
    pub summary: Option<String>,
    /// The body as the site shows it: sanitised HTML.
    pub body: String,
    pub fields: Vec<ShownField>,
    pub kind: String,
    pub member: String,
    pub member_id: u64,
    pub state: State,
    pub reason: Option<String>,
    #[ts(type = "string | null")]
    pub sent_at: Option<Timestamp>,
    /// On the site, while it's live.
    pub url: Option<String>,
    /// The entry in the content editor.
    pub edit_url: String,
    pub trashed: bool,
    /// What staff approve: the entry as shown here (`decisions::version`).
    pub version: String,
}

pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let state = match filters.state.as_str() {
        "live" | "returned" | "draft" | "all" => filters.state.clone(),
        _ => "waiting".to_owned(),
    };
    let mut query = Submission::on_site();
    query = match state.as_str() {
        "live" => query.filter(Submission::state.eq(State::Live)),
        "returned" => query.filter(Submission::state.eq(State::Returned)),
        "draft" => query.filter(Submission::state.eq(State::Draft)),
        "all" => query,
        _ => query.filter(Submission::state.eq(State::Waiting)),
    };
    let order = match state.as_str() {
        "waiting" => query.order_by(Submission::sent_at),
        _ => query.order_by(Submission::updated_at.desc()),
    };
    let page = order.paginate(30).await?.with_query_string();

    let items = Item::on_site()
        .filter(Item::id.is_in(page.items().iter().map(|row| row.page_id).collect::<Vec<_>>()))
        .get()
        .await?;
    let members = User::find_many(page.items().iter().map(|row| row.user_id).collect::<Vec<_>>()).await?;
    let submissions = page.map(|submission| {
        let item = items.iter().find(|item| item.id == submission.page_id);
        Row {
            id: submission.id,
            title: item.map(|item| item.title.clone()).unwrap_or_default(),
            kind: content_types::find(&submission.content_type)
                .map_or_else(|| submission.content_type.clone(), |kind| i18n::trans(kind.singular)),
            member: member_name(&members, submission.user_id),
            state: submission.state,
            sent_at: submission.sent_at,
        }
    });
    let waiting = Submission::on_site()
        .filter(Submission::state.eq(State::Waiting))
        .count()
        .await?;

    Ok(inertia::render(
        "admin/submissions/Index",
        props! {
            submissions,
            "waiting" => waiting,
            "filters" => json!({ "state": state }),
        },
    ))
}

pub async fn show(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Page> {
    let submission = Submission::on_site()
        .find(id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let item = Item::on_site()
        .find(submission.page_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let kind = content_types::of(&item);
    let members = User::find_many(vec![submission.user_id]).await?;

    let reviewed = Reviewed {
        id: submission.id,
        title: item.title.clone(),
        summary: item.excerpt.clone(),
        body: markdown::to_safe_html(&item.body),
        fields: shown::shown(kind.fields, &kind.values(&item)).await?,
        kind: i18n::trans(kind.singular),
        member: member_name(&members, submission.user_id),
        member_id: submission.user_id,
        state: submission.state,
        reason: submission.reason.clone(),
        sent_at: submission.sent_at,
        url: item
            .is_live()
            .then(|| format!("{}{}", seo::site_base(), item.url_in("", item.address()))),
        edit_url: item.admin_path(),
        trashed: item.is_trashed(),
        version: crate::decisions::version(&item),
    };

    Ok(inertia::render(
        "admin/submissions/Show",
        props! {
            "submission" => reviewed,
            "canPublish" => kind.allows(&user, Action::Publish).await?,
        },
    ))
}

fn member_name(members: &[User], id: u64) -> String {
    members
        .iter()
        .find(|member| member.id == id)
        .map_or_else(String::new, |member| format!("{} <{}>", member.name, member.email))
}
