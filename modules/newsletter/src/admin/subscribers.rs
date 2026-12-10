//! The subscriber list, with each one's consent record. Deleting a subscriber erases them (a
//! request to be forgotten); unsubscribing is theirs to do from any email.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Status, Subscriber};
use cms_kernel::models::User;

#[laravel::query]
pub struct SubscriberFilters {
    #[default]
    search: String,
    #[default]
    status: String,
}

pub async fn index(Query(filters): Query<SubscriberFilters>) -> laravel::Result<Page> {
    let mut query = Subscriber::on_site();
    let search = filters.search.trim().replace('%', "");
    if !search.is_empty() {
        query = query.filter(Subscriber::email.like(format!("%{}%", search.to_lowercase())));
    }
    if [Status::Pending, Status::Confirmed, Status::Unsubscribed]
        .iter()
        .any(|status| status.as_str() == filters.status)
    {
        query = query.filter(Subscriber::status.eq(filters.status.as_str()));
    }
    let subscribers = query
        .order_by(Subscriber::id.desc())
        .paginate(50)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "admin/newsletter/Subscribers",
        props! {
            subscribers,
            "counts" => counts(Subscriber::on_site()).await?,
            "filters" => json!({ "search": filters.search, "status": filters.status }),
        },
    ))
}

/// How many of the subscribers in `query` have each status.
pub(crate) async fn counts(
    query: laravel::db::Builder<Subscriber>,
) -> laravel::Result<serde_json::Map<String, serde_json::Value>> {
    let mut counts = serde_json::Map::new();
    for status in [Status::Pending, Status::Confirmed, Status::Unsubscribed] {
        let count = query
            .clone()
            .filter(Subscriber::status.eq(status.as_str()))
            .count()
            .await?;
        counts.insert(status.as_str().to_owned(), json!(count));
    }
    Ok(counts)
}

pub async fn destroy(Authenticated(user): Authenticated<User>, subscriber: Subscriber) -> laravel::Result<Redirect> {
    super::record(
        &user,
        "newsletter.subscriber_deleted",
        format!("Deleted newsletter subscriber {}", subscriber.email),
        Some(("newsletter_subscriber", subscriber.id)),
    )
    .await;
    subscriber.delete().await?;
    inertia::flash("toast", "Subscriber deleted.")?;

    Ok(Redirect::back())
}
