//! Sending a campaign: one queued batch at a time, `NEWSLETTER_PER_MINUTE` emails each, a minute
//! apart, each through the email module (`sending::send`), which checks the suppression list, logs
//! the email under the campaign's reference and keeps within the site's sending rate. A batch
//! skips anyone the log shows the campaign already went to, so a retry, or a resume after a pause,
//! never emails anyone twice. Each start and resume bumps the campaign's `run`, and a batch from an
//! earlier run stops, so there's only ever one chain of batches.

use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use serde_json::json;

use crate::NewsletterConfig;
use crate::models::{Audience, Campaign, Status, Subscriber, SubscriberTag};
use cms_kernel::events::Announced;
use cms_kernel::support::sites;
use cms_module_email::mjml::Values;
use cms_module_email::models::{LinkCount, Send, Tracking};
use cms_module_email::sending::{self, Outgoing};
use cms_module_pages::support::markdown;

/// A campaign pauses itself once it has sent this many emails and too many bounced or were marked
/// as spam (Admin → Settings → Email sets how many).
pub const STOPS_AFTER: i64 = 500;

#[derive(Queueable)]
pub struct SendCampaignBatch {
    pub campaign_id: u64,
    pub run: i32,
}

#[job(tries = 3, backoff = [1.minutes(), 5.minutes()], timeout = 10.minutes())]
impl SendCampaignBatch {
    async fn handle(self) -> laravel::Result<()> {
        let Some(mut campaign) = Campaign::find(self.campaign_id).await? else {
            return Ok(());
        };
        if campaign.status != "sending" || campaign.run != self.run {
            return Ok(());
        }
        sites::enter(campaign.site_id);

        let counts = Counts::of(&campaign).await?;
        counts.keep(&mut campaign).await?;
        if let Some(reason) = stop(&campaign, &counts).await? {
            return pause(&mut campaign, reason).await;
        }

        let per_minute = laravel::config()
            .section::<NewsletterConfig>()
            .per_minute
            .clamp(1, 10_000);
        let batch = recipients(&campaign).limit(per_minute as u64).get().await?;
        let content = content(&campaign);
        let mut last = campaign.last_subscriber_id;
        for subscriber in &batch {
            if !already_sent(&campaign, subscriber).await?
                && let Err(error) = sending::send(outgoing(&campaign, subscriber, &content).await?).await
            {
                update!(campaign {
                    last_subscriber_id: last
                })
                .await?;
                return pause(&mut campaign, error.to_string()).await;
            }
            last = subscriber.id;
        }

        let done = batch.len() < per_minute as usize;
        update!(campaign {
            last_subscriber_id: last,
            status: if done { "sent" } else { "sending" },
            finished_at: if done { Some(laravel::now().timestamp()) } else { None },
        })
        .await?;

        if done {
            // Plugins with the `content` capability may hear it; it names no one.
            cms_kernel::emit!(Announced {
                site_id: campaign.site_id,
                name: "newsletter.campaign_sent",
                data: json!({
                    "id": campaign.id,
                    "subject": campaign.subject,
                    "recipients": campaign.recipients,
                    "sent": campaign.sent_count,
                    "failed": campaign.failed_count,
                    "suppressed": campaign.suppressed_count,
                }),
                people: Vec::new(),
            });
        }
        if !done {
            SendCampaignBatch {
                campaign_id: campaign.id,
                run: campaign.run,
            }
            .dispatch()
            .delay(1.minutes())
            .await?;
        }

        Ok(())
    }
}

/// Starts sending `campaign` now: counts its audience and queues the first batch.
pub async fn start(campaign: &mut Campaign) -> laravel::Result<()> {
    let audience = recipients(campaign).count().await?;
    update!(campaign {
        status: "sending",
        recipients: i32::try_from(audience).unwrap_or(i32::MAX),
        started_at: Some(laravel::now().timestamp()),
        run: campaign.run + 1,
    })
    .await?;
    queue_batch(campaign).await
}

/// Carries on after a pause. After a safety stop, staff have chosen to carry on anyway.
pub async fn resume(campaign: &mut Campaign) -> laravel::Result<()> {
    let stopped = is_safety_stop(&campaign.pause_reason);
    update!(campaign {
        status: "sending",
        paused_at: None,
        pause_reason: "",
        ignore_stops: campaign.ignore_stops || stopped,
        run: campaign.run + 1,
    })
    .await?;
    queue_batch(campaign).await
}

async fn queue_batch(campaign: &Campaign) -> laravel::Result<()> {
    SendCampaignBatch {
        campaign_id: campaign.id,
        run: campaign.run,
    }
    .dispatch()
    .await?;
    Ok(())
}

/// `reason` is `bounces` or `complaints` for a safety stop, an error message, or empty when staff
/// paused it.
pub async fn pause(campaign: &mut Campaign, reason: String) -> laravel::Result<()> {
    let reason: String = reason.chars().take(255).collect();
    update!(campaign {
        status: "paused",
        paused_at: Some(laravel::now().timestamp()),
        pause_reason: reason,
    })
    .await?;
    Ok(())
}

pub fn is_safety_stop(reason: &str) -> bool {
    matches!(reason, "bounces" | "complaints")
}

/// `bounces` or `complaints` once the campaign has sent enough for the rates to mean something
/// and one is over the site's limit.
async fn stop(campaign: &Campaign, counts: &Counts) -> laravel::Result<Option<String>> {
    if campaign.ignore_stops || counts.sent < STOPS_AFTER {
        return Ok(None);
    }
    let settings = cms_kernel::modules::settings::of("email".to_owned()).await?;
    let (bounces, complaints) = (settings.number("stop_bounces"), settings.number("stop_complaints"));
    Ok(if counts.complained * 10_000 > complaints * counts.sent {
        Some("complaints".to_owned())
    } else if counts.bounced * 100 > bounces * counts.sent {
        Some("bounces".to_owned())
    } else {
        None
    })
}

async fn already_sent(campaign: &Campaign, subscriber: &Subscriber) -> laravel::Result<bool> {
    Ok(Send::on_site()
        .filter(Send::reference.eq(campaign.reference()))
        .filter(Send::address_hash.eq(sending::address_hash(&subscriber.email)))
        .count()
        .await?
        > 0)
}

/// The campaign as `subscriber` gets it: in their language, with their own unsubscribe link.
pub async fn outgoing(campaign: &Campaign, subscriber: &Subscriber, content: &str) -> laravel::Result<Outgoing> {
    Ok(Outgoing {
        to: subscriber.email.clone(),
        user_id: None,
        template: campaign.template_key.clone().unwrap_or_else(|| "newsletter".to_owned()),
        locale: subscriber.locale.clone(),
        values: values(
            campaign,
            content,
            unsubscribe_url(subscriber.site_id, &subscriber.token, Some(campaign.id)).await?,
        ),
        source: "newsletter".to_owned(),
        reference: Some(campaign.reference()),
        subject: Some(campaign.subject.clone()),
        tracking: Some(Tracking::parse(&campaign.tracking).unwrap_or(Tracking::Off)),
        utm_campaign: campaign.utm.then(|| campaign.subject.to_lowercase()),
        mjml: campaign.is_mjml().then(|| campaign.body.clone()),
    })
}

/// What fills the template's `{{ content }}`: the Markdown body as HTML. A campaign in MJML is the
/// whole email, so it has none.
pub fn content(campaign: &Campaign) -> String {
    match campaign.is_mjml() {
        true => String::new(),
        false => markdown::to_safe_html(&campaign.body),
    }
}

/// What fills the template: the campaign's body as `{{ content }}`, its subject, and the link.
pub fn values(campaign: &Campaign, content: &str, unsubscribe_url: String) -> Values {
    Values::new()
        .html("content", content)
        .text("subject", campaign.subject.as_str())
        .text("unsubscribe_url", unsubscribe_url)
}

/// The confirmed subscribers a campaign goes to, after the last one a batch reached.
pub fn recipients(campaign: &Campaign) -> laravel::db::Builder<Subscriber> {
    audience(
        campaign.site_id,
        campaign.locale.as_deref(),
        &campaign.audience_filter(),
    )
    .filter(Subscriber::id.gt(campaign.last_subscriber_id))
    .order_by(Subscriber::id.asc())
}

/// The confirmed subscribers of a site in `locale` (or any) and `audience`.
pub fn audience(site_id: u64, locale: Option<&str>, audience: &Audience) -> laravel::db::Builder<Subscriber> {
    let mut query = Subscriber::query()
        .filter(Subscriber::site_id.eq(site_id))
        .filter(Subscriber::status.eq(Status::Confirmed.as_str()));
    if let Some(locale) = locale {
        query = query.filter(Subscriber::locale.eq(locale));
    }
    if !audience.tags.is_empty() {
        let tagged = SubscriberTag::query()
            .filter(SubscriberTag::tag_id.is_in(audience.tags.clone()))
            .select_column(SubscriberTag::subscriber_id);
        query = query.filter(Subscriber::id.is_in(tagged));
    }
    if !audience.sources.is_empty() {
        query = query.filter(Subscriber::source.is_in(audience.sources.clone()));
    }
    if let Some(from) = audience.confirmed_from.as_deref().and_then(day) {
        query = query.filter(Subscriber::confirmed_at.ge(from));
    }
    if let Some(until) = audience.confirmed_until.as_deref().and_then(day) {
        query = query.filter(Subscriber::confirmed_at.lt(until + 24.hours()));
    }
    query
}

/// The start of a `YYYY-MM-DD` day, in UTC.
fn day(date: &str) -> Option<laravel::time::Timestamp> {
    format!("{date}T00:00:00Z").parse().ok()
}

/// What became of a campaign's emails, from the email module's log, and its opens and clicks.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct Counts {
    /// Handed to the mail provider, bounced or not.
    pub sent: i64,
    pub queued: i64,
    pub failed: i64,
    pub suppressed: i64,
    /// Hard and soft bounces.
    pub bounced: i64,
    pub complained: i64,
    pub unsubscribed: i64,
    pub opens: i64,
    pub clicks: i64,
    pub links: Vec<(String, i64)>,
}

impl Counts {
    /// From the log while it has the campaign's emails; after it's pruned, the counts kept then.
    pub async fn of(campaign: &Campaign) -> laravel::Result<Counts> {
        let (opens, clicks, links) = LinkCount::of(&campaign.reference()).await?;
        let status = async |status: &str| -> laravel::Result<i64> {
            Ok(Send::on_site()
                .filter(Send::reference.eq(campaign.reference()))
                .filter(Send::status.eq(status))
                .count()
                .await? as i64)
        };
        let [queued, sent, failed, suppressed, bounced, soft_bounced, complained] = [
            status("queued").await?,
            status("sent").await?,
            status("failed").await?,
            status("suppressed").await?,
            status("bounced").await?,
            status("soft_bounced").await?,
            status("complained").await?,
        ];
        let logged = queued + sent + failed + suppressed + bounced + soft_bounced + complained;
        let unsubscribed = i64::from(campaign.unsubscribed_count);
        Ok(match logged {
            0 => Counts {
                sent: i64::from(campaign.sent_count),
                failed: i64::from(campaign.failed_count),
                suppressed: i64::from(campaign.suppressed_count),
                bounced: i64::from(campaign.bounced_count),
                complained: i64::from(campaign.complained_count),
                unsubscribed,
                opens,
                clicks,
                links,
                ..Counts::default()
            },
            _ => Counts {
                sent: sent + bounced + soft_bounced + complained,
                queued,
                failed,
                suppressed,
                bounced: bounced + soft_bounced,
                complained,
                unsubscribed,
                opens,
                clicks,
                links,
            },
        })
    }

    /// Keeps them on the campaign, for when the log has been pruned.
    pub async fn keep(&self, campaign: &mut Campaign) -> laravel::Result<()> {
        let count = |value: i64| i32::try_from(value).unwrap_or(i32::MAX);
        update!(campaign {
            sent_count: count(self.sent),
            failed_count: count(self.failed),
            suppressed_count: count(self.suppressed),
            bounced_count: count(self.bounced),
            complained_count: count(self.complained),
            open_count: count(self.opens),
            click_count: count(self.clicks),
        })
        .await?;
        Ok(())
    }
}

/// Links go to the subscriber's own site, where their token is looked up.
pub async fn unsubscribe_url(site_id: u64, token: &str, campaign: Option<u64>) -> laravel::Result<String> {
    let query = campaign.map(|id| format!("?campaign={id}")).unwrap_or_default();
    Ok(format!(
        "{}/newsletter/unsubscribe/{token}{query}",
        sites::url_of(site_id).await?
    ))
}

pub async fn confirm_url(site_id: u64, token: &str) -> laravel::Result<String> {
    Ok(format!("{}/newsletter/confirm/{token}", sites::url_of(site_id).await?))
}
