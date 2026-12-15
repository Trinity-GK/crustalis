//! Admin → Submissions → Types: which content types members may post, whether their entries wait
//! for review, and the limits per member (SUBMIT-1, SUBMIT-2, SUBMIT-4).

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::i18n;
use cms_module_pages::support::content_types::{self, Action, PAGE};

use crate::fields;
use crate::models::{Submission, SubmissionType};

/// A content type as this screen shows it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TypeSettings {
    pub key: String,
    pub singular: String,
    pub plural: String,
    pub open: bool,
    pub review: bool,
    pub per_day: i32,
    pub open_limit: i32,
    /// The labels of fields the member form can't fill in; with any, the type can't be opened.
    pub unhandled: Vec<String>,
    /// Members' entries of this type.
    pub entries: u64,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Settings {
    #[serde(default)]
    pub open: bool,
    #[serde(default)]
    pub review: bool,
    #[validate(required, between(1, 100).message("Choose from 1 to 100."))]
    pub per_day: i32,
    #[validate(required, between(1, 100).message("Choose from 1 to 100."))]
    pub open_limit: i32,
}

pub async fn index() -> laravel::Result<Page> {
    let saved = SubmissionType::on_site().get().await?;
    let mut types = Vec::new();
    for kind in content_types::all().into_iter().filter(|kind| kind.key != PAGE.key) {
        let settings = saved.iter().find(|settings| settings.content_type == kind.key);
        types.push(TypeSettings {
            key: kind.key.to_owned(),
            singular: i18n::trans(kind.singular),
            plural: i18n::trans(kind.plural),
            open: settings.is_some_and(|settings| settings.open),
            review: settings.is_none_or(|settings| settings.review),
            per_day: settings.map_or(SubmissionType::PER_DAY, |settings| settings.per_day),
            open_limit: settings.map_or(SubmissionType::OPEN_LIMIT, |settings| settings.open_limit),
            unhandled: fields::unhandled(kind).into_iter().map(i18n::trans).collect(),
            entries: Submission::on_site()
                .filter(Submission::content_type.eq(kind.key))
                .count()
                .await?,
        });
    }

    Ok(inertia::render("admin/submissions/Types", props! { "types" => types }))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(key): Params<String>,
    Valid(input): Valid<Settings>,
) -> laravel::Result<Redirect> {
    let kind = content_types::find(&key)
        .filter(|kind| kind.key != PAGE.key)
        .ok_or_else(|| laravel::abort(404))?;
    if input.open && !fields::unhandled(kind).is_empty() {
        invalid!(open => "Members can't fill in some of this type's fields, so it can't be opened to them.");
    }
    // Without review, members' entries go live on their own: only staff who may publish the type
    // may let them.
    if input.open && !input.review && !kind.allows(&user, Action::Publish).await? {
        invalid!(review => "Only staff who may publish this type can let members' entries skip review.");
    }

    let id = match SubmissionType::of(kind.key).await? {
        Some(mut settings) => {
            update!(settings {
                open: input.open,
                review: input.review,
                per_day: input.per_day,
                open_limit: input.open_limit,
            })
            .await?;
            settings.id
        }
        None => {
            create!(SubmissionType {
                content_type: kind.key,
                open: input.open,
                review: input.review,
                per_day: input.per_day,
                open_limit: input.open_limit,
            })
            .await?
            .id
        }
    };
    Entry::new(
        "submission_type.updated",
        format!("Changed what members may post as {}", kind.plural),
    )
    .by(user.id)
    .on("submission_type", id)
    .with(json!({
        "content_type": kind.key,
        "open": input.open,
        "review": input.review,
        "per_day": input.per_day,
        "open_limit": input.open_limit,
    }))
    .record()
    .await;
    inertia::flash("toast", "Saved.")?;

    Ok(Redirect::back())
}
