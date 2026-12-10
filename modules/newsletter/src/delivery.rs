//! Sending a campaign: one queued batch at a time, `NEWSLETTER_PER_MINUTE` emails each, a minute
//! apart, so a large list doesn't trip the mail provider's limits. Each batch carries on after the
//! last subscriber the previous one reached, so a retry never emails anyone twice.

use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};

use crate::NewsletterConfig;
use crate::mail::CampaignEmail;
use crate::models::{Campaign, Status, Subscriber};
use cms_kernel::support::sites;

#[derive(Queueable)]
pub struct SendCampaignBatch {
    pub campaign: Campaign,
}

#[job(tries = 3, backoff = [1.minutes(), 5.minutes()], timeout = 10.minutes())]
impl SendCampaignBatch {
    async fn handle(self) -> laravel::Result<()> {
        let mut campaign = self.campaign;
        if campaign.status != "sending" {
            return Ok(());
        }

        let per_minute = laravel::config()
            .section::<NewsletterConfig>()
            .per_minute
            .clamp(1, 10_000);
        let batch = recipients(&campaign).limit(per_minute as u64).get().await?;

        let (mut sent, mut failed) = (0, 0);
        let mut last = campaign.last_subscriber_id;
        for subscriber in &batch {
            match mail::to(subscriber.email.as_str())
                .send(email(&campaign, subscriber).await?)
                .await
            {
                Ok(_) => sent += 1,
                Err(error) => {
                    failed += 1;
                    laravel::report(error);
                }
            }
            last = subscriber.id;
        }

        let done = batch.len() < per_minute as usize;
        update!(campaign {
            sent_count: campaign.sent_count + sent,
            failed_count: campaign.failed_count + failed,
            last_subscriber_id: last,
            status: if done { "sent" } else { "sending" },
            finished_at: if done { Some(laravel::now().timestamp()) } else { None },
        })
        .await?;

        if !done {
            SendCampaignBatch { campaign }.dispatch().delay(1.minutes()).await?;
        }

        Ok(())
    }
}

/// The confirmed subscribers a campaign goes to, after the last one a batch reached.
pub fn recipients(campaign: &Campaign) -> laravel::db::Builder<Subscriber> {
    let mut query = Subscriber::query()
        .filter(Subscriber::site_id.eq(campaign.site_id))
        .filter(Subscriber::status.eq(Status::Confirmed.as_str()))
        .filter(Subscriber::id.gt(campaign.last_subscriber_id))
        .order_by(Subscriber::id.asc());
    if let Some(locale) = &campaign.locale {
        query = query.filter(Subscriber::locale.eq(locale.as_str()));
    }
    query
}

/// The campaign as `subscriber` gets it, with their own unsubscribe link.
pub async fn email(campaign: &Campaign, subscriber: &Subscriber) -> laravel::Result<CampaignEmail> {
    Ok(CampaignEmail {
        subject: campaign.subject.clone(),
        body: campaign.body.clone(),
        unsubscribe_url: unsubscribe_url(subscriber.site_id, &subscriber.token, Some(campaign.id)).await?,
        locale: subscriber.locale.clone(),
    })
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
