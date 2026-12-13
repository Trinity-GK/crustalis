//! Demo events (`laravel db:seed demo`), dated from today so `/events` always has some coming up:
//! a weekly run club that takes sign-ups (with a skipped week), a talk and an all-day fair.

use laravel::model::create;
use laravel::time::{ToSpan, Weekday, civil::Date};
use serde_json::json;

use cms_kernel::models::User;
use cms_module_pages::models::{Page, PageStatus};

use crate::events::EVENT;
use crate::models::{EventSignup, GOING};
use crate::schedule::Schedule;

pub async fn demo() -> laravel::Result<()> {
    let Some(admin) = User::first_where(User::email.eq("demo-admin@example.test")).await? else {
        return Ok(());
    };
    let today = laravel::now().date();
    let mut monday = today.tomorrow()?;
    while monday.weekday() != Weekday::Monday {
        monday = monday.tomorrow()?;
    }
    let day = |date: Date, days: i64| -> laravel::Result<Date> { Ok(date.checked_add(days.days())?) };

    let run_club = event(
        &admin,
        "monday-run-club",
        "Monday run club",
        "Five easy kilometres round the park, then coffee. All paces welcome.",
        json!({
            "starts": format!("{monday}T19:00"),
            "ends": format!("{monday}T20:00"),
            "time_zone": "Europe/Amsterdam",
            "repeats": "weekly",
            "repeat_until": day(monday, 7 * 11)?.to_string(),
            "skipped": day(monday, 14)?.to_string(),
            "place": "Vondelpark, north gate",
            "capacity": 12,
            "sign_ups": true,
        }),
    )
    .await?;
    event(
        &admin,
        "rust-for-web-developers",
        "Rust for web developers",
        "An evening talk on building websites in Rust, with time for questions. Watch online too.",
        json!({
            "starts": format!("{}T18:30", day(today, 10)?),
            "ends": format!("{}T20:00", day(today, 10)?),
            "time_zone": "Europe/Amsterdam",
            "place": "Public library, room 2",
            "online": "https://example.test/live",
        }),
    )
    .await?;
    event(
        &admin,
        "spring-fair",
        "Spring fair",
        "Stalls, music and food from the neighbourhood, over two days.",
        json!({
            "starts": format!("{}T00:00", day(today, 24)?),
            "ends": format!("{}T00:00", day(today, 25)?),
            "all_day": true,
            "time_zone": "Asia/Tokyo",
            "place": "Yoyogi Park, Tokyo",
        }),
    )
    .await?;

    let first = Schedule::of(&EVENT.values(&run_club))
        .and_then(|schedule| schedule.upcoming(laravel::now().timestamp()).into_iter().next());
    if let Some(first) = first {
        for (name, email) in [("Ada", "ada@example.test"), ("Grace", "grace@example.test")] {
            create!(EventSignup {
                page_id: run_club.id,
                starts_at: first.starts,
                name: name,
                email: email,
                locale: "en",
                status: GOING,
                token: EventSignup::new_token(),
            })
            .await?;
        }
    }

    Ok(())
}

async fn event(admin: &User, slug: &str, title: &str, body: &str, fields: serde_json::Value) -> laravel::Result<Page> {
    create!(Page {
        author_id: admin.id,
        title: title,
        slug: slug,
        excerpt: body.split('.').next().unwrap_or(body).to_owned() + ".",
        body: body,
        status: PageStatus::Published,
        published_at: laravel::now(),
        content_type: "event",
        fields: Some(fields.to_string()),
    })
    .await
}
