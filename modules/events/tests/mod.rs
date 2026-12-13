//! Events: the event type's dates and repeats, `/events` as a list and a calendar, the iCalendar
//! feed, sign-ups with a waiting list, reminders, and the admin's sign-ups.

use app::models::{AuditLog, User};
use app::testing::{staff_with, with_module};
use cms_module_events::mail::{Kind, SignUpEmail};
use cms_module_events::models::{EventSignup, GOING, WAITING};
use cms_module_pages::models::Page;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

/// A token issued long enough ago to pass the honeypot's timing check.
fn form_token() -> String {
    let issued = laravel::now().timestamp().as_second() - 10;
    laravel::crypt::encrypt_string(&issued.to_string()).unwrap()
}

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

async fn event(slug: &str, title: &str, fields: Value) -> laravel::Result<Page> {
    create!(Page::factory().published() {
        slug: slug,
        title: title,
        content_type: "event",
        fields: Some(fields.to_string()),
    })
    .await
}

/// Mondays at 19:00 in Amsterdam through January, but not on the 18th.
fn run_club() -> Value {
    json!({
        "starts": "2027-01-04T19:00", "ends": "2027-01-04T20:30", "time_zone": "Europe/Amsterdam",
        "repeats": "weekly", "repeat_until": "2027-02-01", "skipped": "2027-01-18",
        "place": "Vondelpark, north gate", "capacity": 1, "sign_ups": true,
    })
}

fn sign_up(event: &Page, starts: &str, email: &str) -> Value {
    json!({
        "event": event.id, "starts": starts, "name": "Runner", "email": email,
        "website": "", "form_token": form_token(),
    })
}

#[laravel::test]
async fn events_1_a_weekly_event_with_a_cancelled_date_in_the_grid_and_the_feed(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-01T12:00:00Z"));
    let run = event("run-club", "Run club", run_club()).await?;

    app.get("/events?view=month&at=2027-01")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("view", "month")
        .equals("period", "2027-01")
        .satisfies("days", |days: Vec<Value>| {
            let on = |date: &str| {
                days.iter()
                    .find(|day| day["date"] == date)
                    .map_or(0, |day| day["dates"].as_array().map_or(0, Vec::len))
            };
            days.len() == 35
                && on("2027-01-04") == 1
                && on("2027-01-11") == 1
                && on("2027-01-18") == 0
                && on("2027-01-25") == 1
                && on("2027-01-05") == 0
        });
    app.get("/events?view=week&at=2027-01-13")
        .await
        .assert_inertia()
        .equals("period", "2027-01-11")
        .has_count("days", 7);

    // One entry with its rule and the skipped date, in its own zone, as Google Calendar reads it.
    let feed = app.get("/events.ics").await;
    feed.assert_ok().assert_header_contains("content-type", "text/calendar");
    let ics = feed.text();
    for line in [
        "BEGIN:VCALENDAR",
        &format!("UID:event-{}@", run.id),
        "SUMMARY:Run club",
        "DTSTART;TZID=Europe/Amsterdam:20270104T190000",
        "DTEND;TZID=Europe/Amsterdam:20270104T203000",
        "RRULE:FREQ=WEEKLY;UNTIL=20270201T180000Z",
        "EXDATE;TZID=Europe/Amsterdam:20270118T190000",
        "LOCATION:Vondelpark\\, north gate",
    ] {
        assert!(ics.contains(line), "{line} in\n{ics}");
    }
    app.get(format!("/events.ics?event={}", run.id))
        .await
        .assert_ok()
        .assert_header_contains("content-disposition", &format!("event-{}.ics", run.id));
    app.get("/events.ics?event=999999").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn events_2_a_sign_up_past_capacity_goes_on_the_waiting_list(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-01T12:00:00Z"));
    let mail = mail::fake();
    let run = event("run-club", "Run club", run_club()).await?;
    let first = "2027-01-04T18:00:00Z";

    app.get("/events/run-club")
        .await
        .assert_inertia()
        .equals("sections.events.signUp.dates.0.starts", first)
        .equals("sections.events.signUp.dates.0.left", 1)
        .has("sections.events.signUp.honeypot.token");

    app.post("/event-sign-ups").json(sign_up(&run, first, "Ann@Example.com")).await.assert_redirect();
    app.post("/event-sign-ups").json(sign_up(&run, first, "bea@example.com")).await.assert_redirect();
    // Signing up twice changes nothing and says the same as the first time.
    app.post("/event-sign-ups").json(sign_up(&run, first, "ann@example.com")).await.assert_redirect();

    let signups = EventSignup::query().order_by(EventSignup::id.asc()).get().await?;
    let found: Vec<(&str, &str)> = signups.iter().map(|signup| (signup.email.as_str(), signup.status.as_str())).collect();
    assert_eq!(found, [("ann@example.com", GOING), ("bea@example.com", WAITING)]);
    mail.assert_queued_where::<SignUpEmail>(|queued| {
        queued.has_to("bea@example.com") && queued.mailable().kind == Kind::Waiting
    });
    mail.assert_queued_where::<SignUpEmail>(|queued| {
        queued.has_to("ann@example.com") && queued.mailable().kind == Kind::Going && queued.mailable().when() == "2027-01-04 19:00 (Europe/Amsterdam)"
    });

    // The next date has its own places.
    app.post("/event-sign-ups")
        .json(sign_up(&run, "2027-01-11T18:00:00Z", "bea@example.com"))
        .await
        .assert_redirect();
    assert_eq!(
        EventSignup::query().filter(EventSignup::status.eq(GOING)).count().await?,
        2
    );
    app.get("/events/run-club")
        .await
        .assert_inertia()
        .equals("sections.events.signUp.dates.0.left", 0);

    Ok(())
}

#[laravel::test]
async fn events_3_a_cancelled_place_goes_to_the_first_one_waiting(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-01T12:00:00Z"));
    let mail = mail::fake();
    let run = event("run-club", "Run club", run_club()).await?;
    let first = "2027-01-04T18:00:00Z";
    for email in ["ann@example.com", "bea@example.com", "cy@example.com"] {
        app.post("/event-sign-ups").json(sign_up(&run, first, email)).await.assert_redirect();
    }
    let ann = EventSignup::first_where(EventSignup::email.eq("ann@example.com")).await?.unwrap();

    app.get(format!("/event-sign-ups/{}", ann.token))
        .await
        .assert_ok()
        .assert_inertia()
        .component("events/SignUp")
        .equals("waiting", false);
    app.delete(format!("/event-sign-ups/{}", ann.token)).await.assert_redirect_to("/events");
    app.get(format!("/event-sign-ups/{}", ann.token)).await.assert_not_found();

    let status = |email: &'static str| async move {
        EventSignup::first_where(EventSignup::email.eq(email)).await.unwrap().unwrap().status
    };
    assert_eq!(status("bea@example.com").await, GOING);
    assert_eq!(status("cy@example.com").await, WAITING);
    mail.assert_queued_where::<SignUpEmail>(|queued| {
        queued.has_to("bea@example.com") && queued.mailable().kind == Kind::MovedUp
    });

    Ok(())
}

#[laravel::test]
async fn events_4_the_list_puts_whats_coming_first_and_keeps_past_events_below(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-10T12:00:00Z"));
    event("fair", "Spring fair", json!({ "starts": "2027-03-01T00:00", "all_day": true, "time_zone": "Asia/Tokyo" })).await?;
    let run = event("run-club", "Run club", run_club()).await?;
    event("talk", "Old talk", json!({ "starts": "2026-11-02T18:00" })).await?;
    create!(Page::factory() { slug: "draft-event", content_type: "event", fields: Some(json!({ "starts": "2027-02-01T10:00" }).to_string()) }).await?;

    app.get("/events")
        .await
        .assert_inertia()
        .component("events/Index")
        .has_count("upcoming", 2)
        // The run club's next date is the 11th: the 4th has passed.
        .equals("upcoming.0.title", "Run club")
        .equals("upcoming.0.starts", "2027-01-11T18:00:00Z")
        .equals("upcoming.0.repeats", "weekly")
        .equals("upcoming.1.title", "Spring fair")
        .equals("upcoming.1.allDay", true)
        .equals("upcoming.1.starts", "2027-02-28T15:00:00Z")
        .has_count("past", 1)
        .equals("past.0.title", "Old talk")
        .equals("feed", "/events.ics");

    let json = app.get("/events.json?limit=1").await;
    json.assert_ok();
    let body: Value = serde_json::from_str(&json.text())?;
    assert_eq!(body["dates"].as_array().map(Vec::len), Some(1));
    assert_eq!(body["dates"][0]["url"], format!("/events/{}", run.slug));
    let none: Value = serde_json::from_str(&app.get("/events.json?tag=nothing").await.text())?;
    assert_eq!(none["dates"], json!([]));
    app.get("/events?tag=nothing").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn events_5_an_event_page_has_its_dates_calendar_links_and_structured_data(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-05T12:00:00Z"));
    let mut fields = run_club();
    fields["sign_ups"] = json!(false);
    let run = event("run-club", "Run club", fields).await?;

    let response = app.get("/events/run-club").await;
    response
        .assert_ok()
        .assert_inertia()
        .equals("sections.events.dates.0.starts", "2027-01-11T18:00:00Z")
        .equals("sections.events.timeZone", "Europe/Amsterdam")
        .equals("sections.events.repeats", "weekly")
        .equals("sections.events.calendar.ics", &format!("/events.ics?event={}", run.id))
        .satisfies("sections.events.calendar.google", |link: String| {
            link.starts_with("https://calendar.google.com/") && link.contains("20270111T180000Z")
        })
        .equals("sections.events.signUp", Value::Null)
        // The section shows the fields, so the page doesn't list them again.
        .has_count("typeFields", 0);
    response.assert_head().schema("Event");
    assert!(response.text().contains(r#""startDate":"2027-01-11T19:00:00+01:00""#), "the next date, in its zone");

    // No sign-ups when the event doesn't take them, nor for a date that has started.
    app.post("/event-sign-ups")
        .json(sign_up(&run, "2027-01-11T18:00:00Z", "ann@example.com"))
        .await
        .assert_invalid(&["starts"]);
    let open = event("open", "Open day", run_club()).await?;
    app.post("/event-sign-ups")
        .json(sign_up(&open, "2027-01-04T18:00:00Z", "ann@example.com"))
        .await
        .assert_invalid(&["starts"]);
    app.post("/event-sign-ups")
        .json(json!({ "event": open.id, "starts": "2027-01-11T18:00:00Z", "name": "Bot", "email": "bot@example.com", "website": "spam" }))
        .await
        .assert_invalid(&["form_token"]);
    assert_eq!(EventSignup::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn events_6_people_with_a_place_get_a_reminder_the_day_before(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T20:00:00Z"));
    let mail = mail::fake();
    let run = event("run-club", "Run club", run_club()).await?;
    let first = at("2027-01-04T18:00:00Z");
    create!(EventSignup::factory() { page_id: run.id, starts_at: first, email: "ann@example.com" }).await?;
    create!(EventSignup::factory() { page_id: run.id, starts_at: first, email: "bea@example.com", status: WAITING }).await?;
    create!(EventSignup::factory() { page_id: run.id, starts_at: at("2027-01-11T18:00:00Z"), email: "cy@example.com" }).await?;

    app.command("events:send-reminders").await.assert_successful();
    app.command("events:send-reminders").await.assert_successful();

    mail.assert_queued_times::<SignUpEmail>(1);
    mail.assert_queued_where::<SignUpEmail>(|queued| {
        queued.has_to("ann@example.com") && queued.mailable().kind == Kind::Reminder
    });

    Ok(())
}

#[laravel::test]
async fn events_7_staff_see_and_cancel_sign_ups(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-01T12:00:00Z"));
    let mail = mail::fake();
    let run = event("run-club", "Run club", run_club()).await?;
    let first = at("2027-01-04T18:00:00Z");
    let ann = create!(EventSignup::factory() { page_id: run.id, starts_at: first, name: "Ann", email: "ann@example.com" }).await?;
    create!(EventSignup::factory() { page_id: run.id, starts_at: first, name: "Bea", email: "bea@example.com", status: WAITING }).await?;

    let editor = staff_with(&["admin.access"]).await?;
    app.get("/admin/events").acting_as(&editor).await.assert_forbidden();

    let organiser = staff_with(&["admin.access", "events.manage"]).await?;
    app.get(format!("/admin/events?event={}&status=waiting", run.id))
        .acting_as(&organiser)
        .await
        .assert_inertia()
        .component("admin/events/Index")
        .has_count("signups.data", 1)
        .equals("signups.data.0.name", "Bea")
        .equals("signups.data.0.event", "Run club")
        .equals("signups.data.0.timeZone", "Europe/Amsterdam")
        .has_count("events", 1);

    let csv = app
        .get("/admin/exports/event-sign-ups?format=csv&status=going")
        .acting_as(&organiser)
        .await;
    csv.assert_ok();
    assert!(csv.text().contains("Run club") && csv.text().contains("ann@example.com") && !csv.text().contains("bea@"));

    app.delete(format!("/admin/events/sign-ups/{}", ann.id))
        .acting_as(&organiser)
        .await
        .assert_redirect();
    let bea = EventSignup::first_where(EventSignup::email.eq("bea@example.com")).await?.unwrap();
    assert_eq!(bea.status, GOING);
    mail.assert_queued_where::<SignUpEmail>(|queued| queued.has_to("bea@example.com") && queued.mailable().kind == Kind::MovedUp);
    assert!(AuditLog::first_where(AuditLog::event.eq("event.sign_up_cancelled")).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn events_8_dates_and_times_are_checked_when_saved(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let input = |fields: Value| {
        json!({
            "title": "Run club", "slug": "run-club", "excerpt": "", "body": "Bring shoes.",
            "status": "published", "fields": fields,
        })
    };

    app.post("/admin/content/event")
        .acting_as(&admin)
        .json(input(json!({ "starts": "next monday", "time_zone": "Mars/Olympus" })))
        .await
        .assert_invalid(&["fields.starts", "fields.time_zone"]);
    app.post("/admin/content/event")
        .acting_as(&admin)
        .json(input(json!({ "starts": "2027-01-04T19:00:30", "time_zone": "Europe/Amsterdam", "repeats": "weekly" })))
        .await
        .assert_redirect_contains("/admin/content/event/");

    let saved = Page::first_where(Page::slug.eq("run-club")).await?.unwrap();
    let fields: Value = serde_json::from_str(saved.fields.as_deref().unwrap_or("{}"))?;
    assert_eq!(fields["starts"], "2027-01-04T19:00");

    Ok(())
}

#[laravel::test]
async fn events_10_the_demo_has_events_coming_up(app: Application) -> laravel::Result<()> {
    app::seeders::demo().await?;

    app.get("/events")
        .await
        .assert_inertia()
        .has_count("upcoming", 3)
        .equals("upcoming.0.title", "Monday run club");
    app.get("/events/monday-run-club")
        .await
        .assert_inertia()
        .equals("sections.events.signUp.dates.0.left", 10);

    Ok(())
}

#[laravel::test(app = events_off)]
async fn events_9_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    event("run-club", "Run club", run_club()).await?;

    app.get("/events").await.assert_not_found();
    app.get("/events.ics").await.assert_not_found();
    app.get("/events/run-club").await.assert_not_found();

    Ok(())
}

fn events_off() -> Application {
    with_module("events", false).create()
}
