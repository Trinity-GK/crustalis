use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use crate::blocks;
use crate::flags::changed;
use crate::models::Experiment;
use crate::results;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_module_pages::models::Page;

#[laravel::input]
#[validate(authenticated)]
pub struct ExperimentInput {
    #[validate(bail, required, max_length(64), regex(r"\A[a-z0-9][a-z0-9_-]*\z").message("Use lowercase letters, numbers, - and _."))]
    key: String,
    #[validate(required, max_length(255))]
    name: String,
    /// What counts as converting: a page reached, such as `/contact/thanks`; a link clicked, by
    /// its full address; a `data-goal` name; or `form:<slug>` for a form sent.
    #[validate(bail, required, max_length(255), regex(r"\A(/[^\s?#]*|https?://\S+|[a-z0-9][a-z0-9_-]*|form:[a-z0-9][a-z0-9_-]*)\z").message("Enter a path starting with /, a link’s full address, a goal name, or form: and a form’s slug."))]
    goal: String,
}

/// A page with the experiment's block.
#[derive(Serialize, TS)]
#[ts(export, rename = "ExperimentPage")]
pub struct UsedOn {
    pub id: u64,
    pub title: String,
}

pub async fn create() -> laravel::Result<InertiaPage> {
    Ok(inertia::render("admin/feature_flags/ExperimentForm", props! {}))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<ExperimentInput>,
) -> laravel::Result<Redirect> {
    if Experiment::on_site()
        .filter(Experiment::key.eq(&input.key))
        .first()
        .await?
        .is_some()
    {
        invalid!(key => "There’s an experiment with this key already.");
    }
    let experiment = create!(Experiment {
        key: &input.key,
        name: input.name.trim(),
        goal: &input.goal,
        versions: 0,
    })
    .await?;
    changed().await?;
    Entry::new(
        "experiment.created",
        format!("Started experiment “{}”", experiment.name),
    )
    .by(user.id)
    .on("experiment", experiment.id)
    .record()
    .await;

    inertia::flash(
        "toast",
        "Experiment started. Add an experiment block with its key to a page.",
    )?;
    Ok(redirect!(show, experiment.id))
}

pub async fn show(experiment: Experiment) -> laravel::Result<InertiaPage> {
    let results = results::of(&experiment).await?;
    let pages = used_on(&experiment.key).await?;

    Ok(inertia::render(
        "admin/feature_flags/Experiment",
        props! { experiment, results, pages },
    ))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, experiment: Experiment) -> laravel::Result<Redirect> {
    let (id, name) = (experiment.id, experiment.name.clone());
    experiment.delete().await?;
    changed().await?;
    Entry::new("experiment.deleted", format!("Removed experiment “{name}”"))
        .by(user.id)
        .on("experiment", id)
        .record()
        .await;

    inertia::flash("toast", "Experiment removed. Its blocks show their first version.")?;
    Ok(redirect!(super::index))
}

/// The site's pages with an `experiment` block for `key`.
pub async fn used_on(key: &str) -> laravel::Result<Vec<UsedOn>> {
    let pages = Page::on_site().filter(Page::body.like("%experiment%")).get().await?;
    Ok(pages
        .into_iter()
        .filter(|page| blocks::keep(&page.body, key, 0).is_some())
        .map(|page| UsedOn {
            id: page.id,
            title: page.title,
        })
        .collect())
}
