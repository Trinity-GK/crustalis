//! Signing up for a date of an event, on its page. Each date has the event's number of places;
//! once they're taken, people go on a waiting list in the order they came, and the first one moves
//! up when someone with a place cancels. Everyone gets an email saying where they stand, with a
//! link to cancel, and a reminder the day before.

use laravel::console::{Console, command};
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use laravel::validation::invalid;

use cms_kernel::support::{honeypot, i18n, seo, sites};

use crate::events::{self, Event};
use crate::mail::{Kind, SignUpEmail};
use crate::models::{EventSignup, GOING, WAITING};

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required)]
    event: u64,
    /// When the chosen date starts, as the event's page gives it.
    #[validate(required)]
    starts: String,
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, email, max_length(255))]
    email: String,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
}

pub async fn store(Valid(input): Valid<SignUp>) -> laravel::Result<Redirect> {
    if !honeypot::passes(input.website.as_deref(), input.form_token.as_deref()) {
        invalid!(form_token => "We couldn't send your sign-up. Please reload the page and try again.");
    }
    let locale = i18n::current();
    let Some(event) = events::find(input.event, &locale).await? else {
        laravel::abort!(404);
    };
    if !event.sign_ups {
        invalid!(starts => "This event doesn’t take sign-ups.");
    }
    let occurrence = input
        .starts
        .parse::<Timestamp>()
        .ok()
        .and_then(|starts| event.schedule.find(starts))
        .filter(|occurrence| occurrence.starts > laravel::now().timestamp());
    if occurrence.is_none() {
        invalid!(starts => "Choose a date that hasn’t started yet.");
    }
    let Some(occurrence) = occurrence else {
        laravel::abort!(422);
    };
    let email = input.email.trim().to_lowercase();

    // Someone signing up twice gets their first sign-up's email again, so the form doesn't tell
    // strangers who's coming.
    let existing = EventSignup::on_site()
        .filter(
            EventSignup::page_id.eq(event.id())
                & EventSignup::starts_at.eq(occurrence.starts)
                & EventSignup::email.eq(email.as_str()),
        )
        .first()
        .await?;
    // An address gets a few emails an hour from this form, from everyone together: a repeat is
    // answered as usual without one, a new sign-up is asked to wait.
    let may_email = honeypot::may_email("event-sign-up", &email).await?;
    if existing.is_some() && !may_email {
        return Ok(Redirect::back());
    }
    if !may_email {
        invalid!(email => "This address has had several sign-up emails just now. Please try again in an hour.");
    }
    let signup = match existing {
        Some(signup) => signup,
        None => {
            let status = match event.capacity {
                Some(capacity) if going(event.id(), occurrence.starts).await? >= capacity as u64 => WAITING,
                _ => GOING,
            };
            create!(EventSignup {
                page_id: event.id(),
                starts_at: occurrence.starts,
                name: input.name.trim(),
                email: email.as_str(),
                locale: locale.as_str(),
                status,
                token: EventSignup::new_token(),
            })
            .await?
        }
    };
    let kind = if signup.status == WAITING {
        Kind::Waiting
    } else {
        Kind::Going
    };
    send(&event, &signup, kind).await?;

    Ok(Redirect::back())
}

/// `/event-sign-ups/{token}`: the sign-up behind an email's cancel link.
pub async fn show(Params(token): Params<String>) -> laravel::Result<Page> {
    let signup = by_token(&token).await?;
    let event = events::find(signup.page_id, &signup.locale).await?;
    seo::describe(&i18n::trans("Your sign-up"), None).await?;
    seo::hide_from_search();

    Ok(inertia::render(
        "events/SignUp",
        props! {
            token,
            "event" => event.as_ref().map(|event| serde_json::json!({
                "title": event.title(),
                "url": event.page.url,
                "allDay": event.schedule.all_day,
                "timeZone": event.schedule.zone_name,
            })),
            "starts" => signup.starts_at.to_string(),
            "waiting" => signup.status == WAITING,
        },
    ))
}

/// Cancels the sign-up; when it had a place, the first one waiting gets it.
pub async fn destroy(Params(token): Params<String>) -> laravel::Result<Redirect> {
    let signup = by_token(&token).await?;
    let (page_id, starts, had_place) = (signup.page_id, signup.starts_at, signup.status == GOING);
    signup.delete().await?;
    if had_place {
        move_up(page_id, starts).await?;
    }

    Ok(Redirect::to("/events").with("status", i18n::trans("Your sign-up is cancelled.")))
}

/// Gives freed places on the date to those waiting longest.
pub async fn move_up(page_id: u64, starts: Timestamp) -> laravel::Result<()> {
    let locale = i18n::current();
    let Some(event) = events::find(page_id, &locale).await? else {
        return Ok(());
    };
    let free = match event.capacity {
        Some(capacity) => (capacity as u64).saturating_sub(going(page_id, starts).await?),
        None => u64::MAX,
    };
    let waiting = EventSignup::on_site()
        .filter(EventSignup::page_id.eq(page_id) & EventSignup::starts_at.eq(starts) & EventSignup::status.eq(WAITING))
        .order_by(EventSignup::id.asc())
        .limit(free.min(1000))
        .get()
        .await?;
    for mut signup in waiting {
        update!(signup { status: GOING }).await?;
        send(&event, &signup, Kind::MovedUp).await?;
    }
    Ok(())
}

async fn going(page_id: u64, starts: Timestamp) -> laravel::Result<u64> {
    EventSignup::on_site()
        .filter(EventSignup::page_id.eq(page_id) & EventSignup::starts_at.eq(starts) & EventSignup::status.eq(GOING))
        .count()
        .await
}

async fn by_token(token: &str) -> laravel::Result<EventSignup> {
    match EventSignup::on_site()
        .filter(EventSignup::token.eq(token))
        .first()
        .await?
    {
        Some(signup) => Ok(signup),
        None => laravel::abort!(404),
    }
}

async fn send(event: &Event, signup: &EventSignup, kind: Kind) -> laravel::Result<()> {
    let base = cms_kernel::support::seo::site_base();
    mail::to(signup.email.as_str())
        .queue(SignUpEmail {
            kind,
            event: event.title().to_owned(),
            starts: signup.starts_at,
            time_zone: event.schedule.zone_name.clone(),
            all_day: event.schedule.all_day,
            place: event.place.clone().or_else(|| event.online.clone()),
            event_url: event.link(),
            cancel_url: format!("{base}/event-sign-ups/{}", signup.token),
            locale: signup.locale.clone(),
        })
        .await
}

/// Emails everyone with a place on a date that starts within a day, once; every hour.
#[command("events:send-reminders")]
pub async fn send_reminders(console: &mut Console) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let soon = now.checked_add(24.hours()).unwrap_or(now);
    let mut sent = 0;
    for site in sites::ids().await? {
        sites::enter(site);
        let due = EventSignup::on_site()
            .filter(
                EventSignup::status.eq(GOING)
                    & EventSignup::reminded_at.is_null()
                    & EventSignup::starts_at.gt(now)
                    & EventSignup::starts_at.le(soon),
            )
            .get()
            .await?;
        for mut signup in due {
            if let Some(event) = events::find(signup.page_id, &signup.locale).await? {
                send(&event, &signup, Kind::Reminder).await?;
                sent += 1;
            }
            update!(signup { reminded_at: Some(now) }).await?;
        }
    }
    sites::leave();

    if sent > 0 {
        console.info(format!("Sent {sent} event reminders."));
    }
    Ok(())
}
