//! Ending an experiment by keeping one version: each page's block becomes that version's Markdown,
//! saved like an edit (the page before is in its revisions), and the experiment stops counting.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::blocks;
use crate::flags::changed;
use crate::models::Experiment;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;
use cms_module_pages::models::{Page, PageRevision};

#[laravel::input]
#[validate(authenticated)]
pub struct Winner {
    #[validate(between(0, 9))]
    version: i32,
}

/// `POST /admin/feature-flags/experiments/{experiment}/winner`
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut experiment: Experiment,
    Valid(winner): Valid<Winner>,
) -> laravel::Result<Redirect> {
    if experiment.ended_at.is_some() {
        invalid!(version => "This experiment has ended already.");
    }
    if experiment.versions > 0 && winner.version >= experiment.versions {
        invalid!(version => "There’s no such version.");
    }

    let mut kept = 0;
    let pages = Page::on_site().filter(Page::body.like("%experiment%")).get().await?;
    for mut page in pages {
        if let Some(body) = blocks::keep(&page.body, &experiment.key, winner.version as usize) {
            PageRevision::snapshot(&page, Some(user.id)).await?;
            update!(page { body: &body }).await?;
            kept += 1;
        }
    }
    update!(experiment {
        winner: Some(winner.version),
        ended_at: Some(laravel::now()),
    })
    .await?;
    changed().await?;
    content_cache::changed().await?;

    let letter = char::from(b'A' + winner.version as u8);
    Entry::new(
        "experiment.ended",
        format!(
            "Kept version {letter} of experiment “{}” on {kept} pages",
            experiment.name
        ),
    )
    .by(user.id)
    .on("experiment", experiment.id)
    .record()
    .await;

    inertia::flash("toast", "Version kept. The pages now show it to everyone.")?;
    Ok(redirect!(super::experiments::show, experiment.id))
}
