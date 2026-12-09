//! Sending a campaign: a test to the signed-in staff member, or the real thing, which counts the
//! audience and hands the first batch to the queue (see `delivery`).

use laravel::inertia;
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::User;
use crate::modules::newsletter::delivery::{SendCampaignBatch, recipients, unsubscribe_url};
use crate::modules::newsletter::mail::CampaignEmail;
use crate::modules::newsletter::models::Campaign;
use crate::support::i18n;

/// A test goes to the staff member's own address, with a dummy unsubscribe link.
pub async fn test(Authenticated(user): Authenticated<User>, campaign: Campaign) -> laravel::Result<Redirect> {
    mail::to(user.email.as_str())
        .queue(CampaignEmail {
            subject: format!("[{}] {}", i18n::trans("Test"), campaign.subject),
            body: campaign.body.clone(),
            unsubscribe_url: unsubscribe_url("test", None),
            locale: campaign.locale.clone().unwrap_or_else(i18n::current),
        })
        .await?;
    inertia::flash("toast", "Test sent to your email address.")?;

    Ok(Redirect::back())
}

pub async fn store(Authenticated(user): Authenticated<User>, mut campaign: Campaign) -> laravel::Result<Redirect> {
    if !campaign.is_draft() {
        inertia::flash("toast", "This campaign was already sent.")?;
        return Ok(Redirect::back());
    }

    let audience = recipients(&campaign).count().await?;
    update!(campaign {
        status: "sending",
        recipients: i32::try_from(audience).unwrap_or(i32::MAX),
        started_at: Some(laravel::now().timestamp()),
    })
    .await?;
    SendCampaignBatch {
        campaign: campaign.clone(),
    }
    .dispatch()
    .await?;

    super::record(
        &user,
        "newsletter.campaign_sent",
        format!("Sent campaign “{}”", campaign.subject),
        Some(("newsletter_campaign", campaign.id)),
    )
    .await;
    inertia::flash("toast", "Sending. The counts update as the batches go out.")?;

    Ok(Redirect::back())
}
