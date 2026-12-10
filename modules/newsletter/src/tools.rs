//! The assistant's tools for the newsletter: the numbers, and writing drafts. Sending stays with
//! people (Admin → Newsletter → a campaign → Send), so no tool sends or tests a campaign.

use laravel::db;
use laravel::validation::Validate;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::MANAGE;
use crate::admin::campaigns::{CampaignInput, draft};
use crate::admin::subscribers::counts;
use crate::models::{Campaign, Subscriber};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "newsletter_overview",
        title: "Newsletter overview",
        description: "How many newsletter subscribers are pending, confirmed and unsubscribed, overall and per language, and the latest campaigns with their status and delivery counts.",
        input: r#"{"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":100,"description":"How many campaigns."}}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: overview,
    },
    Tool {
        name: "newsletter_campaign_draft",
        title: "Draft a newsletter campaign",
        description: "Saves a new newsletter campaign as a draft: a subject and a Markdown body, optionally only for subscribers in one language. It is not sent; a person reviews and sends it from Admin → Newsletter.",
        input: r#"{"type":"object","properties":{"subject":{"type":"string","maxLength":200},"body":{"type":"string","maxLength":100000,"description":"Markdown"},"locale":{"type":"string","description":"A site language code to send only to subscribers in it; leave out for everyone."}},"required":["subject","body"]}"#,
        effect: Effect::Write,
        permission: Some(MANAGE),
        run: create_draft,
    },
];

#[derive(Deserialize)]
struct Campaigns {
    limit: Option<u64>,
}

fn overview(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Campaigns { limit: wanted } = args(input)?;

        let locales: Vec<String> = db::table("newsletter_subscribers")
            .filter(db::col("site_id").eq(cms_kernel::support::sites::current_id()))
            .select(["locale"])
            .distinct()
            .pluck("locale")
            .await?;
        let mut by_language = Map::new();
        for locale in locales {
            let in_language = Subscriber::on_site().filter(Subscriber::locale.eq(locale.as_str()));
            by_language.insert(locale, Value::Object(counts(in_language).await?));
        }

        let campaigns: Vec<Value> = Campaign::on_site()
            .order_by(Campaign::id.desc())
            .limit(limit(wanted))
            .get()
            .await?
            .into_iter()
            .map(|campaign| {
                json!({
                    "id": campaign.id,
                    "subject": campaign.subject,
                    "status": campaign.status,
                    "locale": campaign.locale,
                    "recipients": campaign.recipients,
                    "sent": campaign.sent_count,
                    "failed": campaign.failed_count,
                    "unsubscribed": campaign.unsubscribed_count,
                    "started_at": campaign.started_at,
                    "finished_at": campaign.finished_at,
                    "created_at": campaign.created_at,
                })
            })
            .collect();

        Ok(json!({
            "subscribers": counts(Subscriber::on_site()).await?,
            "subscribers_by_language": by_language,
            "campaigns": campaigns,
        }))
    })
}

fn create_draft(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let input: CampaignInput = args(input)?;
        input.validate().await?;
        let campaign = draft(user, &input).await?;

        Ok(json!({
            "id": campaign.id,
            "subject": campaign.subject,
            "locale": campaign.locale,
            "status": campaign.status,
            "review_at": format!("/admin/newsletter/campaigns/{}", campaign.id),
        }))
    })
}
