//! Switching browser notifications on and off for one browser: on the site for new posts (anyone,
//! no account), and in the admin for a staff member's own notices. The browser's push service
//! gives it an endpoint and keys (`PushManager.subscribe`), which it sends here.

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use cms_kernel::models::User;
use cms_module_pages::models::Tag;

use crate::models::{NOTICES, POSTS, Subscription};
use crate::push;

#[laravel::input]
#[validate(anyone)]
pub struct NewSubscription {
    #[validate(required, max_length(1000))]
    endpoint: String,
    #[validate(required, max_length(100))]
    p256dh: String,
    #[validate(required, max_length(40))]
    auth: String,
    /// For new posts: the tags wanted; none means every post.
    #[serde(default)]
    tags: Vec<u64>,
}

#[laravel::input]
#[validate(anyone)]
pub struct OldSubscription {
    #[validate(required, max_length(1000))]
    endpoint: String,
}

/// The service worker that shows each push, served on the site and the admin.
pub async fn worker() -> Response {
    include_str!("worker.js")
        .into_response()
        .with_header("content-type", "text/javascript; charset=utf-8")
        .with_header("cache-control", "no-cache")
}

/// The tags a visitor can choose from: those on at least one live post.
pub async fn tags() -> laravel::Result<Json<serde_json::Value>> {
    let tags: Vec<_> = Tag::in_use()
        .order_by(Tag::name.asc())
        .limit(200)
        .get()
        .await?
        .into_iter()
        .map(|tag| json!({ "id": tag.id, "name": tag.name }))
        .collect();

    Ok(Json(json!({ "tags": tags })))
}

/// A visitor asks for new posts on this browser.
pub async fn store(Valid(input): Valid<NewSubscription>) -> laravel::Result<Redirect> {
    check(&input)?;
    if !crate::listeners::offered(cms_kernel::support::sites::current_id()).await? {
        return Err(laravel::abort(404));
    }
    let tags: Vec<u64> = match input.tags.is_empty() {
        true => Vec::new(),
        false => {
            Tag::on_site()
                .filter(Tag::id.is_in(input.tags.clone()))
                .pluck(Tag::id)
                .await?
        }
    };
    let tags = (!tags.is_empty()).then(|| json!(tags).to_string());
    keep(&input, POSTS, None, tags).await?;

    Ok(Redirect::back())
}

/// A visitor stops new posts on this browser.
pub async fn destroy(Valid(input): Valid<OldSubscription>) -> laravel::Result<Redirect> {
    forget(&input.endpoint, POSTS, None).await?;

    Ok(Redirect::back())
}

/// A staff member switches their notices on for this browser.
pub async fn store_mine(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewSubscription>,
) -> laravel::Result<Redirect> {
    check(&input)?;
    keep(&input, NOTICES, Some(user.id), None).await?;
    inertia::flash("toast", "Browser notifications are on.")?;

    Ok(Redirect::back())
}

pub async fn destroy_mine(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<OldSubscription>,
) -> laravel::Result<Redirect> {
    forget(&input.endpoint, NOTICES, Some(user.id)).await?;
    inertia::flash("toast", "Browser notifications are off.")?;

    Ok(Redirect::back())
}

fn check(input: &NewSubscription) -> laravel::Result<()> {
    if push::Keys::configured().is_none() {
        return Err(laravel::abort(404));
    }
    // Push services are always on HTTPS and on the internet; anything else would be the site posting
    // to an address of the sender's choosing, such as a service on its own private network.
    if !input.endpoint.starts_with("https://")
        || input.endpoint.parse::<http::Uri>().is_err()
        || cms_kernel::support::public_urls::check_url(&input.endpoint).is_err()
    {
        invalid!(endpoint => "This browser’s push service isn’t supported.");
    }
    if !push::readable(&input.p256dh, &input.auth) {
        invalid!(p256dh => "This browser’s push service isn’t supported.");
    }

    Ok(())
}

/// Stores the browser's subscription for `audience`, or updates it: a browser that signs in as
/// someone else is theirs from then on.
async fn keep(
    input: &NewSubscription,
    audience: &str,
    user_id: Option<u64>,
    tags: Option<String>,
) -> laravel::Result<()> {
    let hash = Subscription::hash(&input.endpoint);
    let existing = Subscription::on_site()
        .filter(Subscription::endpoint_hash.eq(&hash))
        .filter(Subscription::audience.eq(audience))
        .first()
        .await?;

    match existing {
        Some(mut subscription) => {
            update!(subscription {
                user_id,
                p256dh: input.p256dh.clone(),
                auth: input.auth.clone(),
                tags,
            })
            .await?;
        }
        None => {
            create!(Subscription {
                user_id,
                audience,
                endpoint: input.endpoint.clone(),
                endpoint_hash: hash,
                p256dh: input.p256dh.clone(),
                auth: input.auth.clone(),
                tags,
            })
            .await?;
        }
    }

    Ok(())
}

async fn forget(endpoint: &str, audience: &str, user_id: Option<u64>) -> laravel::Result<()> {
    let mut query = Subscription::on_site()
        .filter(Subscription::endpoint_hash.eq(Subscription::hash(endpoint)))
        .filter(Subscription::audience.eq(audience));
    if let Some(user_id) = user_id {
        query = query.filter(Subscription::user_id.eq(user_id));
    }
    query.delete().await?;

    Ok(())
}
