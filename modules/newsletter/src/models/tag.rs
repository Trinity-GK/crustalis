use laravel::model::{create, model};
use laravel::time::Timestamp;
use ts_rs::TS;

use super::Subscriber;

/// A label on subscribers, set by hand, by CSV import or by a sign-up block's `tag:` line, that
/// campaigns can send to.
#[model(table = "newsletter_tags", hooks)]
#[derive(TS)]
#[ts(export, rename = "NewsletterTag")]
pub struct Tag {
    pub id: u64,
    #[default]
    #[serde(skip)]
    pub site_id: u64,
    pub name: String,
    #[ts(skip)]
    #[serde(skip)]
    pub created_at: Timestamp,
    #[ts(skip)]
    #[serde(skip)]
    pub updated_at: Timestamp,
}

cms_kernel::site_owned!(Tag);

/// A subscriber's tag.
#[model(table = "newsletter_subscriber_tags")]
pub struct SubscriberTag {
    pub id: u64,
    pub subscriber_id: u64,
    pub tag_id: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl Tag {
    /// The site's tag called `name` (trimmed, at most 60 characters), made if it's new.
    pub async fn named(name: &str) -> laravel::Result<Option<Tag>> {
        let name: String = name.trim().chars().take(60).collect();
        if name.is_empty() {
            return Ok(None);
        }
        if let Some(tag) = Tag::on_site().filter(Tag::name.eq(name.as_str())).first().await? {
            return Ok(Some(tag));
        }
        Ok(Some(create!(Tag { name: name.as_str() }).await?))
    }

    /// The names of `subscriber`'s tags, sorted.
    pub async fn names_of(subscriber: &Subscriber) -> laravel::Result<Vec<String>> {
        let ids = SubscriberTag::query()
            .filter(SubscriberTag::subscriber_id.eq(subscriber.id))
            .select_column(SubscriberTag::tag_id);
        let mut names: Vec<String> = Tag::query().filter(Tag::id.is_in(ids)).pluck(Tag::name).await?;
        names.sort();
        Ok(names)
    }

    /// Gives `subscriber` exactly these tags, and deletes the site's tags nobody has anymore.
    pub async fn set(subscriber: &Subscriber, names: &[String]) -> laravel::Result<()> {
        SubscriberTag::query()
            .filter(SubscriberTag::subscriber_id.eq(subscriber.id))
            .delete()
            .await?;
        Tag::add(subscriber, names).await?;
        Tag::prune().await
    }

    /// Adds these tags to `subscriber`, keeping the ones they have.
    pub async fn add(subscriber: &Subscriber, names: &[String]) -> laravel::Result<()> {
        for name in names {
            if let Some(tag) = Tag::named(name).await?
                && SubscriberTag::query()
                    .filter(SubscriberTag::subscriber_id.eq(subscriber.id))
                    .filter(SubscriberTag::tag_id.eq(tag.id))
                    .count()
                    .await?
                    == 0
            {
                create!(SubscriberTag {
                    subscriber_id: subscriber.id,
                    tag_id: tag.id,
                })
                .await?;
            }
        }
        Ok(())
    }

    /// Deletes the site's tags that no subscriber has.
    pub async fn prune() -> laravel::Result<()> {
        let used = SubscriberTag::query().select_column(SubscriberTag::tag_id);
        Tag::on_site().filter(Tag::id.is_not_in(used)).delete().await?;
        Ok(())
    }
}
