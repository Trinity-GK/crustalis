use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use ts_rs::TS;

/// A newsletter issue: written in Markdown, sent once to every confirmed subscriber in its language
/// (or all of them), in batches by the queue. The counts are all it tracks: no pixels, no rewritten
/// links.
#[model(table = "newsletter_campaigns", hooks)]
#[derive(TS)]
#[ts(export, rename = "NewsletterCampaign")]
pub struct Campaign {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub subject: String,
    pub body: String,
    /// Only subscribers in this language get it; `None` sends to everyone.
    pub locale: Option<String>,
    #[default]
    /// `draft`, `sending` or `sent`.
    pub status: String,
    #[default]
    pub recipients: i32,
    #[default]
    pub sent_count: i32,
    #[default]
    pub failed_count: i32,
    #[default]
    /// People who unsubscribed with this campaign's link.
    pub unsubscribed_count: i32,
    #[default]
    /// The last subscriber a batch reached, so the next batch carries on after them.
    #[serde(skip)]
    pub last_subscriber_id: u64,
    #[ts(type = "string | null")]
    pub started_at: Option<Timestamp>,
    #[ts(type = "string | null")]
    pub finished_at: Option<Timestamp>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

impl Campaign {
    /// Whether a batch has gone to `subscriber`: they're in its language, and at or before the
    /// last subscriber reached (batches go in id order).
    pub fn reached(&self, subscriber: &super::Subscriber) -> bool {
        !self.is_draft()
            && subscriber.id <= self.last_subscriber_id
            && self.locale.as_ref().is_none_or(|locale| *locale == subscriber.locale)
    }

    pub fn is_draft(&self) -> bool {
        self.status == "draft"
    }
}

cms_kernel::site_owned!(Campaign);

#[factory(Campaign)]
pub struct CampaignFactory;

impl CampaignFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Campaign> {
        create!(Campaign {
            subject: "What's new this month",
            body: "## Hello\n\nWe shipped **three** things.",
            locale: None::<String>,
            status: "draft",
        })
    }
}
