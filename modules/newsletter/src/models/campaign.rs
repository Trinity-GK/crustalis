use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use laravel::validation::Validate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A newsletter issue: written in Markdown into a marketing template of the email module (or as a
/// whole MJML document, for people who want full control), and sent
/// once to the confirmed subscribers in its audience, in batches by the queue, now or at a set
/// time. It can be paused, resumed and cancelled while sending, and pauses itself if too many
/// emails bounce or are marked as spam. Its counts come from the email module's sending log.
#[model(table = "newsletter_campaigns", hooks)]
#[derive(TS)]
#[ts(export, rename = "NewsletterCampaign")]
pub struct Campaign {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub subject: String,
    /// Markdown, or MJML when `format` is `mjml`.
    pub body: String,
    /// `markdown` (the body goes into the template's `{{ content }}`) or `mjml` (the body is the
    /// whole email; the template only says what kind of email it is).
    #[default]
    pub format: String,
    /// Only subscribers in this language get it; `None` sends to everyone.
    pub locale: Option<String>,
    /// The email module's marketing template it's written into; `None` for campaigns sent before
    /// campaigns used templates.
    pub template_key: Option<String>,
    /// Who else it narrows down to, as an [`Audience`] in JSON.
    #[default]
    #[serde(skip)]
    pub audience: String,
    #[default]
    /// `draft`, `scheduled`, `sending`, `paused`, `sent` or `cancelled`.
    pub status: String,
    #[ts(type = "string | null")]
    pub scheduled_at: Option<Timestamp>,
    #[ts(type = "string | null")]
    pub paused_at: Option<Timestamp>,
    /// Why it paused itself, or empty when staff paused it.
    #[default]
    pub pause_reason: String,
    /// Staff resumed it after a safety stop, so it doesn't stop again.
    #[default]
    pub ignore_stops: bool,
    /// Bumped on each start and resume; a batch from an earlier run stops, so a paused and resumed
    /// campaign never has two chains of batches.
    #[default]
    #[serde(skip)]
    pub run: i32,
    /// `off`, `counts` or `person`: at most what the site allows (Admin → Settings → Email).
    #[default]
    pub tracking: String,
    /// Adds UTM tags to links to the site.
    #[default]
    pub utm: bool,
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
    pub suppressed_count: i32,
    #[default]
    pub bounced_count: i32,
    #[default]
    pub complained_count: i32,
    #[default]
    pub open_count: i32,
    #[default]
    pub click_count: i32,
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

    pub fn is_mjml(&self) -> bool {
        self.format == "mjml"
    }

    pub fn is_draft(&self) -> bool {
        self.status == "draft"
    }

    pub fn audience_filter(&self) -> Audience {
        serde_json::from_str(&self.audience).unwrap_or_default()
    }

    /// What its emails are logged and counted under in the email module.
    pub fn reference(&self) -> String {
        format!("newsletter:{}", self.id)
    }
}

/// Which confirmed subscribers a campaign goes to, besides its language: any of `tags`, any of
/// `sources`, and confirmed between the dates (`YYYY-MM-DD`, inclusive). Empty means everyone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS, Validate)]
#[ts(export, rename = "NewsletterAudience")]
#[serde(default, rename_all = "camelCase")]
pub struct Audience {
    #[validate(max_items(100))]
    pub tags: Vec<u64>,
    #[validate(max_items(10))]
    pub sources: Vec<String>,
    #[validate(max_length(10))]
    pub confirmed_from: Option<String>,
    #[validate(max_length(10))]
    pub confirmed_until: Option<String>,
}

cms_kernel::site_owned!(Campaign);

/// An audience saved by name, to pick again in other campaigns: a language (`None` for all) and an
/// [`Audience`].
#[model(table = "newsletter_audiences", hooks)]
pub struct SavedAudience {
    pub id: u64,
    #[default]
    #[serde(skip)]
    pub site_id: u64,
    pub name: String,
    pub locale: Option<String>,
    #[default]
    #[serde(skip)]
    pub filter: String,
    #[serde(skip)]
    pub created_at: Timestamp,
    #[serde(skip)]
    pub updated_at: Timestamp,
}

impl SavedAudience {
    pub fn audience_filter(&self) -> Audience {
        serde_json::from_str(&self.filter).unwrap_or_default()
    }
}

cms_kernel::site_owned!(SavedAudience);

#[factory(Campaign)]
pub struct CampaignFactory;

impl CampaignFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Campaign> {
        create!(Campaign {
            subject: "What's new this month",
            body: "## Hello\n\nWe shipped **three** things.",
            locale: None::<String>,
            template_key: Some("newsletter".to_owned()),
            status: "draft",
        })
    }
}
