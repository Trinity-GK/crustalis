//! Demo bookings (`laravel db:seed demo`): a consultation anyone can book on weekdays and a studio
//! that staff confirm, with a few bookings in the coming days.

use laravel::model::create;
use laravel::time::ToSpan;
use laravel::time::civil::DateTime;

use cms_kernel::models::User;

use crate::models::Service;
use crate::slots::{self, Booker};

const WEEKDAYS: &str = r#"{"week":{"mon":[["09:00","17:00"]],"tue":[["09:00","17:00"]],"wed":[["09:00","17:00"]],"thu":[["09:00","17:00"]],"fri":[["09:00","12:00"]]}}"#;
const STUDIO: &str = r#"{"week":{"tue":[["10:00","18:00"]],"thu":[["10:00","18:00"]],"sat":[["10:00","14:00"]]}}"#;

pub async fn demo() -> laravel::Result<()> {
    let Some(admin) = User::first_where(User::email.eq("demo-admin@example.test")).await? else {
        return Ok(());
    };
    let zone = slots::site_zone().await?;
    let consultation = create!(Service {
        name: "Consultation",
        slug: "consultation",
        description: "Half an hour to talk through your plans, at our office or by phone.",
        length_minutes: 30i64,
        gap_minutes: 0i64,
        hours: WEEKDAYS,
        time_zone: zone.as_str(),
        days_ahead: 30i64,
        notice_minutes: 60i64,
        needs_confirmation: false,
        active: true,
    })
    .await?;
    create!(Service {
        name: "Studio hire",
        slug: "studio",
        description: "The recording studio for an hour. We confirm each booking by email.",
        length_minutes: 60i64,
        gap_minutes: 15i64,
        hours: STUDIO,
        time_zone: zone.as_str(),
        days_ahead: 60i64,
        notice_minutes: 24 * 60i64,
        needs_confirmation: true,
        active: true,
    })
    .await?;

    let today = slots::today(&consultation);
    for (days, hour, name, email) in [
        (1, 10, "Sam Rivera", "sam@example.test"),
        (1, 14, "Noor Haddad", "noor@example.test"),
        (2, 9, "Kenji Mori", "kenji@example.test"),
    ] {
        let Ok(date) = today.checked_add(days.days()) else {
            continue;
        };
        let Ok(at) = DateTime::from_parts(date, laravel::time::civil::time(hour, 0, 0, 0))
            .to_zoned_datetime(consultation.zone())
        else {
            continue;
        };
        let booker = Booker {
            name,
            email,
            user_id: None,
            locale: "en",
            notes: "",
            phone: None,
            created_by: Some(admin.id),
        };
        let _ = slots::take(&consultation, at.timestamp(), booker, true).await?;
    }
    Ok(())
}
