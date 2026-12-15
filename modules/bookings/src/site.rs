//! Booking on the site: `/bookings` lists what can be booked, and each service's page shows a week
//! of free times, which the browser shows in the visitor's own time zone.

use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::ToSpan;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_kernel::support::{honeypot, i18n, seo, texts};

use crate::mail::{BookingEmail, Kind};
use crate::models::{Booking, Service};
use crate::slots::{self, Booker, WEEK};

/// `/bookings`: the services people can book.
pub async fn index() -> laravel::Result<Page> {
    seo::describe(&i18n::trans("Book a time"), None).await?;
    let services: Vec<Value> = Service::on_site()
        .filter(Service::active.eq(true))
        .order_by(Service::name.asc())
        .get()
        .await?
        .iter()
        .map(|service| {
            json!({
                "name": service.name,
                "slug": service.slug,
                "description": service.description,
                "minutes": service.length_minutes,
            })
        })
        .collect();

    Ok(inertia::render("bookings/Index", props! { "services" => services }))
}

#[laravel::query]
pub struct Week {
    /// The first day shown, `YYYY-MM-DD` on the service's clock; today by default.
    from: Option<String>,
}

/// `/bookings/{slug}`: a week of free times and the form.
pub async fn show(Params(slug): Params<String>, Query(week): Query<Week>, auth: Auth<User>) -> laravel::Result<Page> {
    let service = active(&slug).await?;
    seo::describe(&service.name, Some(&service.description)).await?;
    let user = auth.user().await?;

    Ok(inertia::render(
        "bookings/Show",
        props! {
            "service" => described(&service),
            "week" => week_of(&service, week.from.as_deref(), None).await?,
            "honeypot" => honeypot::issue()?,
            "texts" => texts::available(),
            "signedIn" => user.as_ref().map(|user| json!({ "name": user.name, "email": user.email })),
        },
    ))
}

#[laravel::input]
#[validate(anyone)]
pub struct BookingInput {
    /// The chosen time, as the page gives it (UTC).
    #[validate(required)]
    starts: String,
    #[validate(required, max_length(120))]
    name: String,
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(max_length(1000))]
    notes: Option<String>,
    /// For a reminder by text; offered only when the site sends texts.
    #[validate(max_length(30))]
    phone: Option<String>,
    #[serde(default)]
    website: Option<String>,
    #[serde(default)]
    form_token: Option<String>,
}

/// Books a free time. When someone else got there first, the form says so and shows the times
/// still free.
pub async fn store(
    Params(slug): Params<String>,
    auth: Auth<User>,
    Valid(input): Valid<BookingInput>,
) -> laravel::Result<Redirect> {
    if !honeypot::passes(input.website.as_deref(), input.form_token.as_deref()) {
        invalid!(form_token => "We couldn't send your booking. Please reload the page and try again.");
    }
    let service = active(&slug).await?;
    let Ok(starts) = input.starts.parse::<Timestamp>() else {
        invalid!(starts => "Choose one of the free times.");
    };
    let user = auth.user().await?;
    let Ok(phone) = phone_number(input.phone.as_deref()) else {
        invalid!(phone => "Enter the number with its country code, such as +31 6 1234 5678.");
    };
    let email = input.email.trim().to_lowercase();
    if !honeypot::may_email("booking", &email).await? {
        invalid!(email => "This address has had several booking emails just now. Please try again in an hour.");
    }
    let locale = i18n::current();
    let booker = Booker {
        name: input.name.trim(),
        email: &email,
        user_id: user.as_ref().map(|user| user.id),
        locale: &locale,
        notes: input.notes.as_deref().unwrap_or_default().trim(),
        phone,
        created_by: None,
    };
    let Ok(booking) = slots::take(&service, starts, booker, false).await? else {
        invalid!(starts => "Someone has just taken that time. Choose another.");
    };
    let kind = match booking.status.as_str() {
        crate::models::PENDING => Kind::Requested,
        _ => Kind::Booked,
    };
    let token = booking.token.clone();
    send(booking, service, kind).await?;

    Ok(Redirect::to(format!("/bookings/manage/{token}")))
}

/// A service people can book, by its address.
pub async fn active(slug: &str) -> laravel::Result<Service> {
    match Service::on_site()
        .filter(Service::slug.eq(slug) & Service::active.eq(true))
        .first()
        .await?
    {
        Some(service) => Ok(service),
        None => laravel::abort!(404),
    }
}

pub fn described(service: &Service) -> Value {
    json!({
        "name": service.name,
        "slug": service.slug,
        "description": service.description,
        "minutes": service.length_minutes,
        "timeZone": service.time_zone,
        "needsConfirmation": service.needs_confirmation,
    })
}

/// A week of free times from `from` (today when missing, in the past or too far ahead), with the
/// first days of the weeks before and after when they can be booked.
pub async fn week_of(service: &Service, from: Option<&str>, moving: Option<u64>) -> laravel::Result<Value> {
    let today = slots::today(service);
    let last = today.checked_add(service.days_ahead.max(0).days()).unwrap_or(today);
    let from = from
        .and_then(|from| from.parse::<Date>().ok())
        .filter(|from| *from >= today && *from <= last)
        .unwrap_or(today);
    let free = slots::free(service, from, WEEK, moving).await?;
    let previous = from
        .checked_sub(WEEK.days())
        .ok()
        .map(|previous| previous.max(today))
        .filter(|_| from > today);
    let next = from.checked_add(WEEK.days()).ok().filter(|next| *next <= last);

    Ok(json!({
        "from": from.to_string(),
        "previous": previous.map(|date| date.to_string()),
        "next": next.map(|date| date.to_string()),
        "slots": free.iter().map(ToString::to_string).collect::<Vec<_>>(),
    }))
}

/// Emails the person who booked, with the calendar file and their link.
pub async fn send(booking: Booking, service: Service, kind: Kind) -> laravel::Result<()> {
    let email = booking.email.clone();
    mail::to(email.as_str())
        .queue(BookingEmail {
            kind,
            manage_url: manage_url(&booking),
            organizer: laravel::config().mail.from.email().to_owned(),
            host: host(),
            booking,
            service,
        })
        .await
}

/// The site's host name, without scheme or port, which names its bookings in calendar files.
pub fn host() -> String {
    let base = seo::site_base();
    let rest = base.split_once("://").map_or(base.as_str(), |(_, rest)| rest);
    let authority = rest.split('/').next().unwrap_or_default();
    authority
        .rsplit_once(':')
        .map_or(authority, |(host, _)| host)
        .to_owned()
}

/// A typed phone number that isn't one.
#[derive(Debug)]
pub struct NotAPhone;

/// A phone number as typed, in international form; nothing when left empty or when the site sends
/// no texts.
pub fn phone_number(typed: Option<&str>) -> Result<Option<String>, NotAPhone> {
    match typed.map(str::trim).filter(|typed| !typed.is_empty()) {
        Some(_) if !texts::available() => Ok(None),
        Some(typed) => texts::normalize(typed).map(Some).ok_or(NotAPhone),
        None => Ok(None),
    }
}

/// The booking's own page, where its person moves or cancels it.
pub fn manage_url(booking: &Booking) -> String {
    format!(
        "{}/bookings/manage/{}",
        seo::site_base().trim_end_matches('/'),
        booking.token
    )
}
