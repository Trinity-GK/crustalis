//! Free times. A service's slots start at each opening and then every length plus gap, while a
//! booking still fits before it closes. A slot is free when it's far enough ahead, not too far, and
//! clear of every booking holding a time, with the gap on both sides.
//!
//! Taking a slot checks it again inside a transaction, and the unique index on (service, held
//! time) settles two people pressing at once: one gets the booking, the other `Taken`.

use laravel::db;
use laravel::model::{create, update};
use laravel::time::civil::Date;
use laravel::time::{Timestamp, ToSpan};

use crate::models::{Booking, Service};

/// Days of slots shown at once.
pub const WEEK: i64 = 7;

/// Someone else holds the time now.
#[derive(Debug, PartialEq, Eq)]
pub struct Taken;

/// The site's time zone, from the pages settings ("UTC" when unset).
pub async fn site_zone() -> laravel::Result<String> {
    let settings = cms_kernel::modules::settings::of("pages".to_owned()).await?;
    let zone = settings.text("time_zone");
    Ok(if zone.is_empty() {
        "UTC".to_owned()
    } else {
        zone.to_owned()
    })
}

/// Today, on the service's clock.
pub fn today(service: &Service) -> Date {
    laravel::now().timestamp().to_zoned_datetime(service.zone()).date()
}

/// The date a moment falls on, on the service's clock.
pub fn date_of(service: &Service, at: Timestamp) -> Date {
    at.to_zoned_datetime(service.zone()).date()
}

/// Every slot starting on `from` and the `days - 1` days after it, booked or not.
fn all(service: &Service, from: Date, days: i64) -> Vec<(Timestamp, Timestamp)> {
    let Some(hours) = service.opening_hours() else {
        return Vec::new();
    };
    let (zone, length, step) = (
        service.zone(),
        service.length(),
        service.length_minutes.max(1) + service.gap_minutes.max(0),
    );
    let mut slots = Vec::new();
    for offset in 0..days {
        let Ok(date) = from.checked_add(offset.days()) else {
            continue;
        };
        for (open, close) in hours.periods(date, &zone) {
            let mut starts = open;
            while let (Ok(ends), true) = (starts.checked_add(length), slots.len() < 2000) {
                if ends > close {
                    break;
                }
                slots.push((starts, ends));
                let Ok(next) = starts.checked_add(step.minutes()) else {
                    break;
                };
                starts = next;
            }
        }
    }
    slots
}

/// The free start times from `from` for `days` days, leaving out the booking `moving` so its own
/// time counts as free.
pub async fn free(service: &Service, from: Date, days: i64, moving: Option<u64>) -> laravel::Result<Vec<Timestamp>> {
    let now = laravel::now().timestamp();
    let earliest = now.checked_add(service.notice_minutes.max(0).minutes()).unwrap_or(now);
    let last = today(service)
        .checked_add(service.days_ahead.max(0).days())
        .unwrap_or(today(service));
    let slots: Vec<(Timestamp, Timestamp)> = all(service, from, days)
        .into_iter()
        .filter(|(starts, _)| *starts >= earliest && date_of(service, *starts) <= last)
        .collect();
    let (Some(first), Some(end)) = (
        slots.iter().map(|slot| slot.0).min(),
        slots.iter().map(|slot| slot.1).max(),
    ) else {
        return Ok(Vec::new());
    };
    let held = held(service, first, end, moving).await?;

    Ok(slots
        .into_iter()
        .filter(|slot| !held.iter().any(|booking| clashes(service, *slot, booking)))
        .map(|(starts, _)| starts)
        .collect())
}

/// Bookings holding a time near `from`..`to`, the gap included.
async fn held(
    service: &Service,
    from: Timestamp,
    to: Timestamp,
    moving: Option<u64>,
) -> laravel::Result<Vec<(Timestamp, Timestamp)>> {
    let gap = service.gap();
    let from = from.checked_sub(gap).unwrap_or(from);
    let to = to.checked_add(gap).unwrap_or(to);
    Ok(Booking::on_site()
        .filter(
            Booking::service_id.eq(service.id)
                & Booking::held_from.is_not_null()
                & Booking::starts_at.lt(to)
                & Booking::ends_at.gt(from),
        )
        .get()
        .await?
        .into_iter()
        .filter(|booking| Some(booking.id) != moving)
        .map(|booking| (booking.starts_at, booking.ends_at))
        .collect())
}

/// Whether a slot comes within the gap of a booking.
fn clashes(service: &Service, (starts, ends): (Timestamp, Timestamp), (from, to): &(Timestamp, Timestamp)) -> bool {
    let gap = service.gap();
    let from = from.checked_sub(gap).unwrap_or(*from);
    let to = to.checked_add(gap).unwrap_or(*to);
    starts < to && ends > from
}

/// Whether `starts` is one of the free slots now.
pub async fn is_free(service: &Service, starts: Timestamp, moving: Option<u64>) -> laravel::Result<bool> {
    Ok(free(service, date_of(service, starts), 1, moving)
        .await?
        .contains(&starts))
}

/// Whether a time staff choose by hand is clear of other bookings (it needn't be a slot).
pub async fn is_clear(service: &Service, starts: Timestamp, moving: Option<u64>) -> laravel::Result<bool> {
    let ends = starts.checked_add(service.length()).unwrap_or(starts);
    Ok(held(service, starts, ends, moving)
        .await?
        .iter()
        .all(|booking| !clashes(service, (starts, ends), booking)))
}

/// Who a new booking is for.
pub struct Booker<'a> {
    pub name: &'a str,
    pub email: &'a str,
    pub user_id: Option<u64>,
    pub locale: &'a str,
    pub notes: &'a str,
    /// In international form, for a reminder by text.
    pub phone: Option<String>,
    pub created_by: Option<u64>,
}

/// Takes the time for `booker`: a slot, or for staff (`by_hand`) any clear time.
pub async fn take(
    service: &Service,
    starts: Timestamp,
    booker: Booker<'_>,
    by_hand: bool,
) -> laravel::Result<Result<Booking, Taken>> {
    let status = match service.needs_confirmation && !by_hand {
        true => crate::models::PENDING,
        false => crate::models::CONFIRMED,
    };
    let ends = starts.checked_add(service.length()).unwrap_or(starts);
    let made = db::transaction(async |_tx| {
        let open = match by_hand {
            true => is_clear(service, starts, None).await?,
            false => is_free(service, starts, None).await?,
        };
        if !open {
            return Ok(None);
        }
        create!(Booking {
            service_id: service.id,
            starts_at: starts,
            ends_at: ends,
            held_from: Some(starts),
            name: booker.name,
            email: booker.email,
            user_id: booker.user_id,
            locale: booker.locale,
            status,
            token: Booking::new_token(),
            sequence: 0i64,
            notes: booker.notes,
            phone: booker.phone.clone(),
            created_by: booker.created_by,
        })
        .await
        .map(Some)
    })
    .await;

    settled(made)
}

/// Moves a booking to `starts`: a free slot, or for staff any clear time.
pub async fn move_to(
    service: &Service,
    booking: &mut Booking,
    starts: Timestamp,
    by_hand: bool,
) -> laravel::Result<Result<(), Taken>> {
    let ends = starts.checked_add(service.length()).unwrap_or(starts);
    let sequence = booking.sequence + 1;
    let id = booking.id;
    let moved = db::transaction(async |_tx| {
        let open = match by_hand {
            true => is_clear(service, starts, Some(id)).await?,
            false => is_free(service, starts, Some(id)).await?,
        };
        if !open {
            return Ok(None);
        }
        update!(booking {
            starts_at: starts,
            ends_at: ends,
            held_from: Some(starts),
            sequence: sequence,
            reminded_at: None::<Timestamp>,
        })
        .await
        .map(Some)
    })
    .await;

    settled(moved)
}

fn settled<T>(result: laravel::Result<Option<T>>) -> laravel::Result<Result<T, Taken>> {
    match result {
        Ok(Some(done)) => Ok(Ok(done)),
        Ok(None) => Ok(Err(Taken)),
        Err(error) if db::is_unique_violation(&error) => Ok(Err(Taken)),
        Err(error) => Err(error),
    }
}
