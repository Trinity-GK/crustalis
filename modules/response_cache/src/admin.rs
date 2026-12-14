//! Admin → Settings → Response cache (`response_cache.manage`): which routes a site caches, how it's
//! answering, and a button that empties the site's cache.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;

use crate::State;
use crate::rules::{self, Parameters, Routes, Rules};

/// Checked as `Rules::checked` checks the rules, so live validation and saving agree and every
/// problem shows at once.
#[laravel::input]
#[validate(authenticated)]
pub struct RulesInput {
    on: bool,
    #[serde(default)]
    #[validate(Routes)]
    routes: Vec<String>,
    #[validate(required, between(1, 10080).message("Choose from 1 to 10080 minutes."))]
    lifetime: i64,
    #[validate(required, between(10, 100000).message("Choose from 10 to 100,000 pages."))]
    max_pages: i64,
    #[serde(default)]
    #[validate(Parameters)]
    parameters: Vec<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let (stats, last_change) = match State::current() {
        Some(state) => (Some(state.stats.of_site().await?), state.changes.last().await),
        None => (None, None),
    };

    Ok(inertia::render(
        "admin/response_cache/Index",
        props! {
            "rules" => Rules::of_site().await?,
            "offered" => rules::offered(),
            "stats" => stats,
            "lastChange" => last_change,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<RulesInput>,
) -> laravel::Result<Redirect> {
    let rules = Rules {
        on: input.on,
        routes: input.routes,
        lifetime: input.lifetime,
        max_pages: input.max_pages,
        parameters: input.parameters,
    };
    // `RulesInput` already held the rules to `checked`; this tidies them.
    let rules = rules.checked().map_err(|found| {
        let mut errors = InvalidInput::new();
        for (field, message) in found {
            errors.add(field, message);
        }
        laravel::Error::from(errors)
    })?;

    // Saving writes `settings`, which empties every cached page, so the new rules apply at once.
    rules.save().await?;

    let summary = match rules.on {
        true => format!("Cached {} route(s) for visitors", rules.routes.len()),
        false => "Turned the response cache off".to_owned(),
    };
    Entry::new("response_cache.updated", summary).by(user.id).record().await;
    inertia::flash("toast", "Response cache saved.")?;

    Ok(Redirect::back())
}

/// Empties this site's cache: its pages are built afresh on their next visit.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    content_cache::changed().await?;

    Entry::new("response_cache.cleared", "Emptied the response cache")
        .by(user.id)
        .record()
        .await;
    inertia::flash("toast", "The cache was emptied.")?;

    Ok(Redirect::back())
}
