//! Admin → Settings → Rate limits (`rate_limits.manage`): the limits staff set on the site's
//! addresses. `limits` applies them.

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

use crate::limits;
use crate::models::{MAX_REQUESTS, METHODS, PERIODS, RateLimit, normalize_pattern, only_protected};

#[laravel::input]
#[validate(authenticated)]
pub struct RateLimitInput {
    #[validate(required, max_length(255))]
    path: String,
    #[validate(required)]
    method: String,
    #[validate(required)]
    max_requests: i64,
    #[validate(required)]
    per: String,
    #[validate(max_length(500))]
    note: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let rules = RateLimit::on_site().order_by(RateLimit::path).get().await?;

    Ok(inertia::render(
        "admin/rate_limits/Index",
        props! { "rateLimits" => rules },
    ))
}

pub async fn create() -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/rate_limits/Form",
        props! { "rateLimit" => None::<RateLimit> },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Form(input): Form<RateLimitInput>,
) -> laravel::Result<Redirect> {
    let path = checked(&input, None).await?;
    let rule = create!(RateLimit {
        path: &path,
        method: &input.method,
        max_requests: input.max_requests,
        per: &input.per,
        note: note(&input),
    })
    .await?;
    limits::forget();

    Entry::new("rate_limit.created", format!("Added a rate limit on {path}"))
        .by(user.id)
        .on("rate_limit", rule.id)
        .record()
        .await;
    inertia::flash("toast", "Rate limit added.")?;

    Ok(redirect!(index))
}

pub async fn edit(rate_limit: RateLimit) -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/rate_limits/Form",
        props! { "rateLimit" => rate_limit },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut rate_limit: RateLimit,
    Form(input): Form<RateLimitInput>,
) -> laravel::Result<Redirect> {
    let path = checked(&input, Some(rate_limit.id)).await?;
    update!(rate_limit {
        path: &path,
        method: &input.method,
        max_requests: input.max_requests,
        per: &input.per,
        note: note(&input),
    })
    .await?;
    limits::forget();

    Entry::new("rate_limit.updated", format!("Changed the rate limit on {path}"))
        .by(user.id)
        .on("rate_limit", rate_limit.id)
        .record()
        .await;
    inertia::flash("toast", "Rate limit saved.")?;

    Ok(redirect!(index))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, rate_limit: RateLimit) -> laravel::Result<Redirect> {
    let (id, path) = (rate_limit.id, rate_limit.path.clone());
    rate_limit.delete().await?;
    limits::forget();

    Entry::new("rate_limit.deleted", format!("Removed the rate limit on {path}"))
        .by(user.id)
        .on("rate_limit", id)
        .record()
        .await;
    inertia::flash("toast", "Rate limit removed.")?;

    Ok(redirect!(index))
}

fn note(input: &RateLimitInput) -> Option<String> {
    input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(str::to_owned)
}

/// The tidied pattern, or why the rule can't be saved.
async fn checked(input: &RateLimitInput, editing: Option<u64>) -> laravel::Result<String> {
    let Some(path) = normalize_pattern(&input.path) else {
        invalid!(path => "Enter a path on this site starting with /, ending in /* to cover everything under it.");
    };
    if only_protected(&path) {
        invalid!(path => "The admin, the API and the files pages load can't be limited here.");
    }
    if !METHODS.contains(&input.method.as_str()) {
        invalid!(method => "Choose all requests, reading or sending.");
    }
    if !(1..=MAX_REQUESTS).contains(&input.max_requests) {
        invalid!(max_requests => "Enter a number from 1 to 100,000.");
    }
    if !PERIODS.contains(&input.per.as_str()) {
        invalid!(per => "Choose a minute, an hour or a day.");
    }
    let taken = RateLimit::on_site()
        .filter(RateLimit::path.eq(&path) & RateLimit::method.eq(&input.method))
        .first()
        .await?
        .is_some_and(|other| Some(other.id) != editing);
    if taken {
        invalid!(path => "This address already has a limit for these requests. Edit that one instead.");
    }

    Ok(path)
}
