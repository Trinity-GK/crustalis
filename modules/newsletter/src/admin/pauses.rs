//! Pausing a campaign that's sending, and resuming it. Batches carry on after the last subscriber
//! reached, so a resume never emails anyone twice; resuming after a safety stop carries on anyway.

use laravel::inertia;
use laravel::prelude::*;

use crate::delivery;
use crate::models::Campaign;
use cms_kernel::models::User;

pub async fn store(Authenticated(user): Authenticated<User>, mut campaign: Campaign) -> laravel::Result<Redirect> {
    if campaign.status != "sending" {
        inertia::flash("toast", "This campaign isn't sending.")?;
        return Ok(Redirect::back());
    }
    delivery::pause(&mut campaign, String::new()).await?;
    super::record(
        &user,
        "newsletter.campaign_paused",
        format!("Paused campaign “{}”", campaign.subject),
        Some(("newsletter_campaign", campaign.id)),
    )
    .await;
    inertia::flash("toast", "Paused. Resume it to carry on where it stopped.")?;

    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, mut campaign: Campaign) -> laravel::Result<Redirect> {
    if campaign.status != "paused" {
        inertia::flash("toast", "This campaign isn't paused.")?;
        return Ok(Redirect::back());
    }
    delivery::resume(&mut campaign).await?;
    super::record(
        &user,
        "newsletter.campaign_resumed",
        format!("Resumed campaign “{}”", campaign.subject),
        Some(("newsletter_campaign", campaign.id)),
    )
    .await;
    inertia::flash("toast", "Resumed. It carries on where it stopped.")?;

    Ok(Redirect::back())
}
