//! Bookings: free slots from opening hours, booking with an email and calendar file, the last slot
//! going to one of two people, moving and cancelling by the emailed link, reminders, the admin week,
//! staff confirmation, the private feed, and the data export.

use app::models::{AuditLog, User};
use app::testing::{staff_with, sudo, with_module};
use cms_module_bookings::calendar::{self, Method};
use cms_module_bookings::mail::{BookingEmail, Kind};
use cms_module_bookings::models::{Booking, CANCELLED, CONFIRMED, PENDING, Service};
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

/// Mondays 09:00 to 10:00 in Amsterdam (08:00 to 09:00 UTC in January), but not on 11 January:
/// two half-hour slots a week.
async fn consultation(confirm: bool) -> laravel::Result<Service> {
    let hours = json!({
        "week": { "mon": [["09:00", "10:00"]] },
        "exceptions": [{ "date": "2027-01-11", "hours": [] }],
    });
    create!(Service {
        name: "Consultation",
        slug: "consultation",
        length_minutes: 30i64,
        gap_minutes: 0i64,
        hours: hours.to_string(),
        time_zone: "Europe/Amsterdam",
        days_ahead: 30i64,
        notice_minutes: 60i64,
        needs_confirmation: confirm,
        active: true,
    })
    .await
}

fn booking(starts: &str, email: &str) -> Value {
    json!({ "starts": starts, "name": "Ann", "email": email, "website": "", "form_token": form_token() })
}

async fn token_of(email: &str) -> laravel::Result<String> {
    Ok(Booking::first_where(Booking::email.eq(email))
        .await?
        .expect("a booking")
        .token)
}

#[laravel::test]
async fn bookings_1_free_slots_follow_the_hours_and_a_booking_takes_one(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T12:00:00Z"));
    let mail = mail::fake();
    consultation(false).await?;

    app.get("/bookings").await.assert_inertia().has_count("services", 1);
    app.get("/bookings/consultation")
        .await
        .assert_inertia()
        .component("bookings/Show")
        .equals("week.slots", json!(["2027-01-04T08:00:00Z", "2027-01-04T08:30:00Z"]))
        .equals("week.from", "2027-01-03");
    app.get("/bookings/consultation?from=2027-01-10")
        .await
        .assert_inertia()
        .has_count("week.slots", 0);

    let response = app
        .post("/bookings/consultation")
        .json(booking("2027-01-04T08:30:00Z", "Ann@Example.com"))
        .await;
    let token = token_of("ann@example.com").await?;
    response.assert_redirect_to(format!("/bookings/manage/{token}"));

    mail.assert_queued_where::<BookingEmail>(|queued| {
        let email = queued.mailable();
        queued.has_to("ann@example.com")
            && email.kind == Kind::Booked
            && email.when() == "2027-01-04 09:30 (Europe/Amsterdam)"
            && email.manage_url.ends_with(&format!("/bookings/manage/{token}"))
    });
    app.get("/bookings/consultation")
        .await
        .assert_inertia()
        .equals("week.slots", json!(["2027-01-04T08:00:00Z"]));

    // Not a slot: off the grid, past the notice, or on a closed day.
    for starts in [
        "2027-01-04T08:10:00Z",
        "2027-01-03T12:30:00Z",
        "2027-01-11T08:00:00Z",
        "soon",
    ] {
        app.post("/bookings/consultation")
            .json(booking(starts, "bea@example.com"))
            .await
            .assert_invalid(&["starts"]);
    }

    Ok(())
}

/// The plan's "done when": two people pressing for the last slot at once get one booking and one
/// "just taken".
#[laravel::test]
async fn bookings_2_two_presses_on_the_last_slot_make_one_booking(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T12:00:00Z"));
    let _mail = mail::fake();
    let service = consultation(false).await?;
    create!(Booking {
        service_id: service.id,
        starts_at: at("2027-01-04T08:00:00Z"),
        ends_at: at("2027-01-04T08:30:00Z"),
        held_from: Some(at("2027-01-04T08:00:00Z")),
        name: "Early",
        email: "early@example.com",
        locale: "en",
        status: CONFIRMED,
        token: Booking::new_token(),
        sequence: 0i64,
    })
    .await?;

    let (first, second) = tokio::join!(
        app.post("/bookings/consultation")
            .json(booking("2027-01-04T08:30:00Z", "ann@example.com")),
        app.post("/bookings/consultation")
            .json(booking("2027-01-04T08:30:00Z", "bea@example.com")),
    );
    let taken = [&first, &second]
        .iter()
        .filter(|response| {
            response.status() == 302 && response.header("location").is_some_and(|to| to.contains("/manage/"))
        })
        .count();
    assert_eq!(taken, 1, "exactly one of them books the slot");
    let held = Booking::query()
        .filter(Booking::starts_at.eq(at("2027-01-04T08:30:00Z")))
        .count()
        .await?;
    assert_eq!(held, 1);
    let loser = if first.header("location").is_some_and(|to| to.contains("/manage/")) {
        second
    } else {
        first
    };
    loser.assert_invalid(&["starts"]);

    // The index holds the line even if two got past the check.
    let twice = create!(Booking {
        service_id: service.id,
        starts_at: at("2027-01-04T08:30:00Z"),
        ends_at: at("2027-01-04T09:00:00Z"),
        held_from: Some(at("2027-01-04T08:30:00Z")),
        name: "Sneaky",
        email: "sneaky@example.com",
        locale: "en",
        status: CONFIRMED,
        token: Booking::new_token(),
        sequence: 0i64,
    })
    .await;
    assert!(twice.as_ref().is_err_and(laravel::db::is_unique_violation), "{twice:?}");

    Ok(())
}

/// The plan's other "done when": a moved booking sends a new calendar file that replaces the old
/// entry, and a cancelled one frees its time.
#[laravel::test]
async fn bookings_3_moving_sends_a_new_calendar_file_and_cancelling_frees_the_time(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T12:00:00Z"));
    let mail = mail::fake();
    consultation(false).await?;
    app.post("/bookings/consultation")
        .json(booking("2027-01-04T08:00:00Z", "ann@example.com"))
        .await;
    let token = token_of("ann@example.com").await?;
    let manage = format!("/bookings/manage/{token}");

    app.get(&manage)
        .await
        .assert_inertia()
        .component("bookings/Manage")
        .equals("booking.status", CONFIRMED)
        .equals("week.slots", json!(["2027-01-04T08:00:00Z", "2027-01-04T08:30:00Z"]));

    app.put(&manage)
        .json(json!({ "starts": "2027-01-04T08:30:00Z" }))
        .await
        .assert_redirect_to(&manage);
    let moved = Booking::first_where(Booking::token.eq(token.as_str())).await?.unwrap();
    assert_eq!((moved.starts_at, moved.sequence), (at("2027-01-04T08:30:00Z"), 1));
    let queued = mail.queued::<BookingEmail>();
    let email = queued
        .iter()
        .map(|queued| queued.mailable())
        .find(|email| email.kind == Kind::Moved)
        .expect("a moved email");
    let file = &calendar::invitation(
        &email.booking,
        &email.service,
        "example.test",
        "shop@example.test",
        Method::Request,
    );
    assert!(
        file.contains(&format!("UID:booking-{}@example.test", moved.id)),
        "{file}"
    );
    assert!(
        file.contains("SEQUENCE:1\r\n") && file.contains("DTSTART:20270104T083000Z\r\n"),
        "{file}"
    );
    assert!(
        file.contains("METHOD:REQUEST") && file.contains("ATTENDEE;CN=\"Ann\":mailto:ann@example.com"),
        "{file}"
    );

    app.delete(&manage).await.assert_redirect_to(&manage);
    let cancelled = Booking::first_where(Booking::token.eq(token.as_str())).await?.unwrap();
    assert_eq!((cancelled.status.as_str(), cancelled.held_from), (CANCELLED, None));
    mail.assert_queued_where::<BookingEmail>(|queued| queued.mailable().kind == Kind::Cancelled);
    app.get("/bookings/consultation")
        .await
        .assert_inertia()
        .has_count("week.slots", 2);
    app.put(&manage)
        .json(json!({ "starts": "2027-01-04T08:00:00Z" }))
        .await
        .assert_invalid(&["starts"]);
    app.get("/bookings/manage/not-a-token").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn bookings_4_confirmed_bookings_get_a_reminder_the_day_before(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T12:00:00Z"));
    let mail = mail::fake();
    let service = consultation(true).await?;
    for (starts, email, status) in [
        ("2027-01-04T08:00:00Z", "ann@example.com", CONFIRMED),
        ("2027-01-04T08:30:00Z", "bea@example.com", PENDING),
        ("2027-01-18T08:00:00Z", "cy@example.com", CONFIRMED),
    ] {
        create!(Booking {
            service_id: service.id,
            starts_at: at(starts),
            ends_at: at(starts),
            held_from: Some(at(starts)),
            name: "Someone",
            email: email,
            locale: "en",
            status: status,
            token: Booking::new_token(),
            sequence: 0i64,
        })
        .await?;
    }

    app.command("bookings:send-reminders").await.assert_successful();
    app.command("bookings:send-reminders").await.assert_successful();

    mail.assert_queued_times::<BookingEmail>(1);
    mail.assert_queued_where::<BookingEmail>(|queued| {
        queued.has_to("ann@example.com") && queued.mailable().kind == Kind::Reminder
    });

    Ok(())
}

#[laravel::test]
async fn bookings_5_staff_see_the_week_confirm_book_by_hand_and_subscribe(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T12:00:00Z"));
    let mail = mail::fake();
    let service = consultation(true).await?;
    app.post("/bookings/consultation")
        .json(booking("2027-01-04T08:00:00Z", "ann@example.com"))
        .await;
    let ann = Booking::first_where(Booking::email.eq("ann@example.com"))
        .await?
        .unwrap();
    assert_eq!(ann.status, PENDING);
    mail.assert_queued_where::<BookingEmail>(|queued| queued.mailable().kind == Kind::Requested);

    let editor = staff_with(&["admin.access"]).await?;
    app.get("/admin/bookings").acting_as(&editor).await.assert_forbidden();

    let staff = staff_with(&["admin.access", "bookings.manage"]).await?;
    let feed = std::cell::RefCell::new(String::new());
    app.get("/admin/bookings?week=2027-01-06")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .component("admin/bookings/Index")
        .satisfies("feed", |url: String| {
            feed.replace(url);
            true
        })
        .equals("days.0", "2027-01-04")
        .has_count("bookings", 1)
        .equals("bookings.0.time", "09:00")
        .equals("bookings.0.status", PENDING)
        .equals("pending", json!({ "count": 1, "first": "2027-01-04" }));

    app.post(format!("/admin/bookings/{}/confirmation", ann.id))
        .acting_as(&staff)
        .await
        .assert_redirect();
    assert_eq!(Booking::find(ann.id).await?.unwrap().status, CONFIRMED);
    mail.assert_queued_where::<BookingEmail>(|queued| queued.mailable().kind == Kind::Confirmed);
    assert!(
        AuditLog::first_where(AuditLog::event.eq("booking.confirmed"))
            .await?
            .is_some()
    );

    // By hand: any clear time, not only a slot, but not on top of Ann.
    let by_hand = |time: &str, email: &str| json!({ "service_id": service.id, "date": "2027-01-05", "time": time, "name": "Caller", "email": email, "send_email": false });
    app.post("/admin/bookings")
        .acting_as(&staff)
        .json(by_hand("14:15", "caller@example.com"))
        .await
        .assert_redirect_to("/admin/bookings?week=2027-01-05");
    let caller = Booking::first_where(Booking::email.eq("caller@example.com"))
        .await?
        .unwrap();
    assert_eq!(
        (caller.starts_at, caller.status.as_str()),
        (at("2027-01-05T13:15:00Z"), CONFIRMED)
    );
    app.post("/admin/bookings")
        .acting_as(&staff)
        .json(json!({ "service_id": service.id, "date": "2027-01-04", "time": "09:15", "name": "Late", "email": "late@example.com" }))
        .await
        .assert_invalid(&["time"]);

    let feed = feed.into_inner();
    let path = feed
        .split_once("://")
        .and_then(|(_, rest)| rest.split_once('/'))
        .map(|(_, path)| format!("/{path}"))
        .unwrap();
    let ics = app.get(&path).await;
    ics.assert_ok();
    assert!(
        ics.text().contains("SUMMARY:Consultation: Ann") && ics.text().contains("DTSTART:20270105T131500Z"),
        "{}",
        ics.text()
    );
    app.get("/bookings/calendar.ics?k=00").await.assert_forbidden();

    // When someone who had the address leaves, staff make a new one and the old one stops working.
    app.post("/admin/bookings/feed-address")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.post("/admin/bookings/feed-address")
        .acting_as(&staff)
        .await
        .assert_redirect();
    app.get(&path).await.assert_forbidden();
    let renewed = std::cell::RefCell::new(String::new());
    app.get("/admin/bookings")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .satisfies("feed", |url: String| {
            renewed.replace(url);
            true
        });
    let renewed = renewed.into_inner();
    assert_ne!(renewed, feed);
    app.get(&renewed[renewed.find("/bookings/").unwrap()..]).await.assert_ok();
    assert!(
        AuditLog::first_where(AuditLog::event.eq("booking.feed_renewed"))
            .await?
            .is_some()
    );

    app.delete(format!("/admin/bookings/{}", ann.id))
        .acting_as(&staff)
        .await
        .assert_redirect();
    assert_eq!(Booking::find(ann.id).await?.unwrap().status, CANCELLED);

    Ok(())
}

#[laravel::test]
async fn bookings_6_services_are_checked_when_saved(app: Application) -> laravel::Result<()> {
    let staff = staff_with(&["admin.access", "bookings.manage"]).await?;
    let service = |slug: &str, hours: Value, zone: &str| {
        json!({
            "name": "Studio", "slug": slug, "length_minutes": 60, "gap_minutes": 15, "hours": hours,
            "time_zone": zone, "days_ahead": 60, "notice_minutes": 0, "needs_confirmation": true, "active": true,
        })
    };
    let week = json!({ "week": { "tue": [["10:00", "18:00"]] } });

    app.post("/admin/bookings/services")
        .acting_as(&staff)
        .json(service("studio", week.clone(), "Europe/Amsterdam"))
        .await
        .assert_redirect_to("/admin/bookings/services");
    let studio = Service::first_where(Service::slug.eq("studio")).await?.unwrap();
    assert!(studio.needs_confirmation && studio.opening_hours().is_some());

    app.post("/admin/bookings/services")
        .acting_as(&staff)
        .json(service("studio-2", json!({}), "Europe/Amsterdam"))
        .await
        .assert_invalid(&["hours"]);
    app.post("/admin/bookings/services")
        .acting_as(&staff)
        .json(service("studio-2", week.clone(), "Mars/Olympus"))
        .await
        .assert_invalid(&["time_zone"]);
    app.post("/admin/bookings/services")
        .acting_as(&staff)
        .json(service("studio", week.clone(), "Europe/Amsterdam"))
        .await
        .assert_invalid(&["slug"]);
    app.post("/admin/bookings/services")
        .acting_as(&staff)
        .json(service("Not A Slug", week, "Europe/Amsterdam"))
        .await
        .assert_invalid(&["slug"]);

    create!(Booking {
        service_id: studio.id,
        starts_at: at("2027-01-05T09:00:00Z"),
        ends_at: at("2027-01-05T10:00:00Z"),
        held_from: Some(at("2027-01-05T09:00:00Z")),
        name: "Band",
        email: "band@example.com",
        locale: "en",
        status: CONFIRMED,
        token: Booking::new_token(),
        sequence: 0i64,
    })
    .await?;
    app.delete(format!("/admin/bookings/services/{}", studio.id))
        .acting_as(&staff)
        .await
        .assert_redirect_to("/admin/bookings/services");
    assert_eq!(
        (Service::query().count().await?, Booking::query().count().await?),
        (0, 0)
    );

    Ok(())
}

/// GDPR-1 and GDPR-2: bookings made with an account or its address are in the export and go with
/// the account.
#[cfg(module = "accounts")]
#[laravel::test]
async fn bookings_7_are_in_the_data_export_and_go_with_the_account(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T12:00:00Z"));
    let _mail = mail::fake();
    consultation(false).await?;
    let user = create!(User::factory() { email: "ada@example.com", password: "Correct-Horse-42" }).await?;
    app.post("/bookings/consultation")
        .acting_as(&user)
        .json(booking("2027-01-04T08:00:00Z", "other@example.com"))
        .await;
    app.post("/bookings/consultation")
        .json(booking("2027-01-04T08:30:00Z", "ada@example.com"))
        .await;
    assert_eq!(Booking::query().count().await?, 2);

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    let data: Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["modules"]["bookings"].as_array().map(Vec::len), Some(2));

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "Correct-Horse-42")])
        .await
        .assert_redirect_to("/");
    assert_eq!(Booking::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn bookings_8_the_demo_has_services_and_bookings(app: Application) -> laravel::Result<()> {
    app::seeders::demo().await?;

    app.get("/bookings").await.assert_inertia().has_count("services", 2);
    assert_eq!(Booking::query().count().await?, 3);

    Ok(())
}

#[laravel::test(app = bookings_off)]
async fn bookings_9_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    consultation(false).await?;

    app.get("/bookings").await.assert_not_found();
    app.get("/bookings/consultation").await.assert_not_found();

    Ok(())
}

fn bookings_off() -> Application {
    with_module("bookings", false).create()
}

/// The list and each service that takes bookings are among the site's public pages, so the sitemap
/// lists them.
#[cfg(module = "sitemap")]
#[laravel::test]
async fn bookings_10_services_that_take_bookings_are_public_pages(app: Application) -> laravel::Result<()> {
    let mut paused = consultation(false).await?;
    laravel::model::update!(paused { slug: "paused", active: false }).await?;
    consultation(false).await?;

    let xml = app.get("/sitemap.xml").await.assert_ok().text();
    assert!(xml.contains("/bookings</loc>"), "{xml}");
    assert!(xml.contains("/bookings/consultation</loc>"));
    assert!(!xml.contains("/bookings/paused"));

    Ok(())
}
