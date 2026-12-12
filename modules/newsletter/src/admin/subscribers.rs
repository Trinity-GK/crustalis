//! The subscriber list, with each one's consent record. Deleting a subscriber erases them (a
//! request to be forgotten); unsubscribing is theirs to do from any email.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{Status, Subscriber, SubscriberTag, Tag};
use cms_kernel::models::User;

#[laravel::query]
pub struct SubscriberFilters {
    #[default]
    search: String,
    #[default]
    status: String,
    /// A tag's id.
    tag: Option<u64>,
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
    if let Some(tag) = filters.tag {
        let tagged = SubscriberTag::query()
            .filter(SubscriberTag::tag_id.eq(tag))
            .select_column(SubscriberTag::subscriber_id);
        query = query.filter(Subscriber::id.is_in(tagged));
    }
    let subscribers = query
        .order_by(Subscriber::id.desc())
        .paginate(50)
        .await?
        .with_query_string();
    let ids: Vec<u64> = subscribers.items().iter().map(|subscriber| subscriber.id).collect();
    let links = SubscriberTag::query()
        .filter(SubscriberTag::subscriber_id.is_in(ids))
        .get()
        .await?;
    let names: std::collections::HashMap<u64, String> = Tag::on_site()
        .filter(Tag::id.is_in(links.iter().map(|link| link.tag_id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .map(|tag| (tag.id, tag.name))
        .collect();
    let mut tags_of: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for link in &links {
        if let Some(name) = names.get(&link.tag_id) {
            tags_of
                .entry(link.subscriber_id.to_string())
                .or_default()
                .push(name.clone());
        }
    }
    tags_of.values_mut().for_each(|names| names.sort());

    Ok(inertia::render(
        "admin/newsletter/Subscribers",
        props! {
            subscribers,
            "counts" => counts(Subscriber::on_site()).await?,
            "tags" => Tag::on_site().order_by(Tag::name.asc()).get().await?,
            "tagsOf" => tags_of,
            "filters" => json!({ "search": filters.search, "status": filters.status, "tag": filters.tag }),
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
    SubscriberTag::query()
        .filter(SubscriberTag::subscriber_id.eq(subscriber.id))
        .delete()
        .await?;
    subscriber.delete().await?;
    Tag::prune().await?;
    inertia::flash("toast", "Subscriber deleted.")?;

    Ok(Redirect::back())
}
