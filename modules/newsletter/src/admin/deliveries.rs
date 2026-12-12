//! Sending a campaign: a test to the signed-in staff member, the real thing now or at a set time,
//! and cancelling (see `delivery`). Pausing is in `pauses`.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::delivery::{self, content, unsubscribe_url, values};
use crate::models::Campaign;
use cms_kernel::models::User;
use cms_kernel::support::i18n;
use cms_module_email::models::Tracking;
use cms_module_email::sending::{self, NO_POSTAL_ADDRESS, Outgoing};

#[laravel::input]
#[validate(authenticated)]
pub struct TestInput {
    /// The language of the template to test; empty for the campaign's or the admin's.
    #[serde(default)]
    #[validate(max_length(16))]
    locale: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DeliveryInput {
    /// When to send it, as an RFC 3339 date and time; empty sends it now.
    #[serde(default)]
    #[validate(max_length(40))]
    send_at: Option<String>,
}

/// A test goes to the staff member's own address, with a dummy unsubscribe link, untracked.
pub async fn test(
    Authenticated(user): Authenticated<User>,
    campaign: Campaign,
    Valid(input): Valid<TestInput>,
) -> laravel::Result<Redirect> {
    let locale = input
        .locale
        .filter(|locale| i18n::locales().is_supported(locale))
        .or_else(|| campaign.locale.clone())
        .unwrap_or_else(i18n::current);
    let sent = sending::send(Outgoing {
        to: user.email.clone(),
        user_id: Some(user.id),
        template: campaign.template_key.clone().unwrap_or_else(|| "newsletter".to_owned()),
        locale,
        values: values(
            &campaign,
            &content(&campaign),
            unsubscribe_url(campaign.site_id, "test", None).await?,
        ),
        source: "test".to_owned(),
        subject: Some(format!("[{}] {}", i18n::trans("Test"), campaign.subject)),
        tracking: Some(Tracking::Off),
        mjml: campaign.is_mjml().then(|| campaign.body.clone()),
        ..Outgoing::default()
    })
    .await;
    let toast = match sent {
        Ok(sent) if sent.status == "suppressed" => "Not sent: your address is on the suppression list.",
        Ok(_) => "Test sent to your email address.",
        Err(error) if error.to_string() == NO_POSTAL_ADDRESS => NO_POSTAL_ADDRESS,
        Err(error) => return Err(error),
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}

/// Sends a draft now, or schedules it.
pub async fn store(
    Authenticated(user): Authenticated<User>,
    mut campaign: Campaign,
    Valid(input): Valid<DeliveryInput>,
) -> laravel::Result<Redirect> {
    if !campaign.is_draft() {
        inertia::flash("toast", "This campaign was already sent.")?;
        return Ok(Redirect::back());
    }
    let email = cms_kernel::modules::settings::of("email".to_owned()).await?;
    if email.text("postal_address").trim().is_empty() {
        inertia::flash("toast", NO_POSTAL_ADDRESS)?;
        return Ok(Redirect::back());
    }

    let send_at = match input.send_at.as_deref().map(str::trim).filter(|at| !at.is_empty()) {
        None => None,
        Some(at) => match at.parse::<Timestamp>() {
            Ok(at) if at > laravel::now().timestamp() => Some(at),
            Ok(_) => invalid!(send_at => "Choose a time in the future."),
            Err(_) => invalid!(send_at => "Choose a date and time."),
        },
    };

    match send_at {
        Some(at) => {
            update!(campaign {
                status: "scheduled",
                scheduled_at: Some(at),
            })
            .await?;
            super::record(
                &user,
                "newsletter.campaign_scheduled",
                format!("Scheduled campaign “{}”", campaign.subject),
                Some(("newsletter_campaign", campaign.id)),
            )
            .await;
            inertia::flash("toast", "Scheduled. It goes out at the time you chose.")?;
        }
        None => {
            delivery::start(&mut campaign).await?;
            super::record(
                &user,
                "newsletter.campaign_sent",
                format!("Sent campaign “{}”", campaign.subject),
                Some(("newsletter_campaign", campaign.id)),
            )
            .await;
            inertia::flash("toast", "Sending. The counts update as the batches go out.")?;
        }
    }

    Ok(Redirect::back())
}

/// Takes a scheduled campaign back to a draft, or stops one that's sending or paused for good.
pub async fn destroy(Authenticated(user): Authenticated<User>, mut campaign: Campaign) -> laravel::Result<Redirect> {
    match campaign.status.as_str() {
        "scheduled" => {
            update!(campaign {
                status: "draft",
                scheduled_at: None,
            })
            .await?;
            super::record(
                &user,
                "newsletter.campaign_unscheduled",
                format!("Unscheduled campaign “{}”", campaign.subject),
                Some(("newsletter_campaign", campaign.id)),
            )
            .await;
            inertia::flash("toast", "Unscheduled. The campaign is a draft again.")?;
        }
        "sending" | "paused" => {
            update!(campaign {
                status: "cancelled",
                finished_at: Some(laravel::now().timestamp()),
            })
            .await?;
            super::record(
                &user,
                "newsletter.campaign_cancelled",
                format!("Cancelled campaign “{}”", campaign.subject),
                Some(("newsletter_campaign", campaign.id)),
            )
            .await;
            inertia::flash("toast", "Cancelled. Nobody else gets this campaign.")?;
        }
        _ => inertia::flash("toast", "This campaign isn't sending.")?,
    }

    Ok(Redirect::back())
}
