//! Text messages: booking reminders by text within the monthly limit, the limit stopping texts with
//! a notice to admins, staff checking their number and getting notices by text, Twilio and Vonage,
//! and the data export.

use app::models::{Permission, User};
use app::modules::notifications::models::{Notification, NotificationChoice};
use app::notices::{self, Audience, Notice};
use app::support::texts::{self, Outcome, Text};
use app::testing::{set_module_setting, staff_with, sudo, with_module};
use cms_module_bookings::models::{Booking, CONFIRMED, Service};
use cms_module_sms::SmsConfig;
use cms_module_sms::models::{HELD, Phone, SENT, TextMessage};
use cms_module_sms::providers;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{mail, sms};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

async fn consultation() -> laravel::Result<Service> {
    create!(Service {
        name: "Consultation",
        slug: "consultation",
        length_minutes: 30i64,
        hours: json!({ "week": { "mon": [["09:00", "17:00"]] } }).to_string(),
        time_zone: "Europe/Amsterdam",
        days_ahead: 30i64,
        notice_minutes: 0i64,
        needs_confirmation: false,
        active: true,
    })
    .await
}

async fn booked(service: &Service, starts: &str, phone: &str) -> laravel::Result<Booking> {
    create!(Booking {
        service_id: service.id,
        starts_at: at(starts),
        ends_at: at(starts),
        held_from: Some(at(starts)),
        name: "Ann",
        email: format!("{}@example.com", phone.trim_start_matches('+')),
        locale: "en",
        status: CONFIRMED,
        token: Booking::new_token(),
        sequence: 0i64,
        phone: Some(phone.to_owned()),
    })
    .await
}

/// The plan's "done when", first half: a booking reminder goes out by text through the fake.
#[laravel::test]
async fn sms_1_a_booking_reminder_goes_out_by_text(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T12:00:00Z"));
    let _mail = mail::fake();
    let texts = sms::fake();
    let service = consultation().await?;
    let booking = booked(&service, "2027-01-04T09:00:00Z", "+31612345678").await?;

    app.command("bookings:send-reminders").await.assert_successful();

    texts.assert_queued_times(1);
    texts.assert_queued_where(|text| {
        text.to() == "+31612345678"
            && text.text().contains("Consultation tomorrow at 10:00")
            && text.text().contains(&format!("/bookings/manage/{}", booking.token))
    });
    let sent = TextMessage::query().get().await?;
    assert_eq!(
        (sent.len(), sent[0].status.as_str(), sent[0].ending.as_str()),
        (1, SENT, "678")
    );
    assert_eq!(sent[0].purpose, "bookings.reminder");

    // The booking form offers a number now the site sends texts, and checks it.
    app.get("/bookings/consultation")
        .await
        .assert_inertia()
        .equals("texts", true);
    let form = |phone: &str| {
        json!({
            "starts": "2027-01-04T13:00:00Z", "name": "Bea", "email": "bea@example.com", "phone": phone,
            "website": "", "form_token": laravel::crypt::encrypt_string(&(laravel::now().timestamp().as_second() - 10).to_string()).unwrap(),
        })
    };
    app.post("/bookings/consultation")
        .json(form("06 1234"))
        .await
        .assert_invalid(&["phone"]);
    app.post("/bookings/consultation")
        .json(form("+44 20 7946 0958"))
        .await
        .assert_redirect();
    let bea = Booking::first_where(Booking::email.eq("bea@example.com"))
        .await?
        .unwrap();
    assert_eq!(bea.phone.as_deref(), Some("+442079460958"));

    Ok(())
}

/// The other half: the monthly limit stops the next text, and admins hear about it once.
#[laravel::test]
async fn sms_2_the_monthly_limit_holds_texts_back_and_tells_admins(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2027-01-03T12:00:00Z"));
    let _mail = mail::fake();
    let texts = sms::fake();
    set_module_setting("sms", "monthly_limit", "1").await?;
    let admin = staff_with(&["admin.access", "settings.manage"]).await?;
    let service = consultation().await?;
    booked(&service, "2027-01-04T09:00:00Z", "+31611111111").await?;
    booked(&service, "2027-01-04T10:00:00Z", "+31622222222").await?;
    booked(&service, "2027-01-04T11:00:00Z", "+31633333333").await?;

    app.command("bookings:send-reminders").await.assert_successful();

    texts.assert_queued_times(1);
    let held = TextMessage::query()
        .filter(TextMessage::status.eq(HELD))
        .count()
        .await?;
    assert_eq!(held, 2);
    let told: Vec<Notification> = Notification::query()
        .filter(Notification::user_id.eq(admin.id) & Notification::kind.eq("sms.limit_reached"))
        .get()
        .await?;
    assert_eq!(told.len(), 1, "one notice for the month, not one per held text");
    assert_eq!(
        told[0].view("en").text,
        "Text messages have stopped: this month’s limit of 1 is used up."
    );

    // A new month starts afresh.
    app.travel_to(at("2027-02-01T00:30:00Z"));
    assert_eq!(
        texts::send(Text::new("+31644444444", "Hello", "test.hello")).await?,
        Outcome::Queued
    );

    let staff = staff_with(&["admin.access", "sms.manage"]).await?;
    app.get("/admin/sms")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .component("admin/sms/Index")
        .equals("sent", 1)
        .equals("limit", 1)
        .equals("provider", "laravel")
        .has_count("texts", 1);
    app.get("/admin/sms").acting_as(&admin).await.assert_forbidden();

    Ok(())
}

/// Staff check their number with a texted code, then get the notices they choose by text.
#[laravel::test]
async fn sms_3_staff_check_their_number_and_get_notices_by_text(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let texts = sms::fake();
    let editor = staff_with(&["admin.access", "pages.view", "pages.publish"]).await?;

    app.put("/admin/sms/phone")
        .acting_as(&editor)
        .json(json!({ "number": "0612345678" }))
        .await
        .assert_invalid(&["number"]);
    app.put("/admin/sms/phone")
        .acting_as(&editor)
        .json(json!({ "number": "+31 6 1234 5678" }))
        .await
        .assert_redirect_to("/admin/sms/phone");
    let code: String = texts.queued()[0].text().chars().take(6).collect();
    assert!(code.chars().all(|c| c.is_ascii_digit()), "{code}");

    let wrong = if code == "000000" { "111111" } else { "000000" };
    app.post("/admin/sms/phone/verification")
        .acting_as(&editor)
        .json(json!({ "code": wrong }))
        .await
        .assert_invalid(&["code"]);
    app.get("/admin/sms/phone")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("phone.verified", false);
    app.post("/admin/sms/phone/verification")
        .acting_as(&editor)
        .json(json!({ "code": code }))
        .await
        .assert_redirect_to("/admin/sms/phone");
    let phone = Phone::first_where(Phone::user_id.eq(editor.id)).await?.unwrap();
    assert!(phone.verified_at.is_some() && phone.code.is_none());
    app.get("/admin/sms/phone")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("phone", json!({ "number": "••• ••• 678", "verified": true }))
        .equals("modules.sms.phone", "••• ••• 678");

    // Off until chosen.
    let notice = || {
        Notice::new(
            notices::CHANGE_PROPOSED,
            Audience::Permission(Permission::Module("pages.publish")),
            "A change to “:title” waits for review",
        )
        .with("title", "About")
    };
    notices::send(notice()).await;
    texts.assert_queued_times(1);

    create!(NotificationChoice {
        user_id: editor.id,
        kind: notices::CHANGE_PROPOSED,
        channel: "sms",
        enabled: true
    })
    .await?;
    notices::send(notice()).await;
    texts.assert_queued_times(2);
    texts.assert_queued_where(|text| {
        text.to() == "+31612345678" && text.text().ends_with("A change to “About” waits for review")
    });

    Ok(())
}

fn config(provider: &str) -> SmsConfig {
    SmsConfig {
        enabled: true,
        provider: provider.to_owned(),
        twilio_account_sid: "AC123".to_owned(),
        twilio_auth_token: "token".to_owned(),
        vonage_api_key: "key".to_owned(),
        vonage_api_secret: "secret".to_owned(),
    }
}

#[laravel::test]
async fn sms_4_twilio_and_vonage_get_the_text(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.twilio.com/*",
            client::response().status(201).json(json!({ "sid": "SM1" })),
        )
        .with("rest.nexmo.com/sms/json", json!({ "messages": [{ "status": "0" }] }));

    providers::twilio(&config("twilio"), "+15555550100", "+31612345678", "Hi").await?;
    http.assert_sent(|request| {
        request.url() == "https://api.twilio.com/2010-04-01/Accounts/AC123/Messages.json"
            && request.has_header("authorization", "Basic QUMxMjM6dG9rZW4=")
            && request.data()["To"] == "+31612345678"
            && request.data()["From"] == "+15555550100"
            && request.data()["Body"] == "Hi"
    });

    providers::vonage(&config("vonage"), "+15555550100", "+31612345678", "Hi").await?;
    http.assert_sent(|request| {
        request.url() == "https://rest.nexmo.com/sms/json"
            && request.data()["to"] == "31612345678"
            && request.data()["from"] == "15555550100"
            && request.data()["api_key"] == "key"
    });

    let refused = client::fake().with("api.twilio.com/*", 401).with(
        "rest.nexmo.com/sms/json",
        json!({ "messages": [{ "status": "4", "error-text": "Bad Credentials" }] }),
    );
    assert!(
        providers::twilio(&config("twilio"), "+1", "+31612345678", "Hi")
            .await
            .is_err()
    );
    let error = providers::vonage(&config("vonage"), "+1", "+31612345678", "Hi")
        .await
        .unwrap_err();
    assert!(error.to_string().contains("Bad Credentials"), "{error}");
    drop(refused);

    Ok(())
}

/// GDPR-1 and GDPR-2: the number is in the export and goes with the account.
#[cfg(module = "accounts")]
#[laravel::test]
async fn sms_5_the_number_is_in_the_export_and_goes_with_the_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", password: "Correct-Horse-42" }).await?;
    create!(Phone {
        user_id: user.id,
        number: "+31612345678",
        verified_at: Some(laravel::now().timestamp())
    })
    .await?;
    create!(TextMessage {
        user_id: Some(user.id),
        purpose: "sms.notice",
        ending: "678",
        status: SENT
    })
    .await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["modules"]["sms"]["phone"]["number"], "+31612345678");
    assert_eq!(data["modules"]["sms"]["texts_sent_to_you"], 1);

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "Correct-Horse-42")])
        .await
        .assert_redirect_to("/");
    assert_eq!(Phone::query().count().await?, 0);
    assert_eq!(
        TextMessage::first_where(TextMessage::purpose.eq("sms.notice"))
            .await?
            .unwrap()
            .user_id,
        None
    );

    Ok(())
}

#[laravel::test(app = sms_off)]
async fn sms_6_switched_off_nothing_is_texted(app: Application) -> laravel::Result<()> {
    let texts = sms::fake();
    let staff = staff_with(&["admin.access", "sms.manage"]).await?;

    assert_eq!(
        texts::send(Text::new("+31612345678", "Hello", "test.hello")).await?,
        Outcome::Unavailable
    );
    assert!(!texts::available());
    texts.assert_nothing_sent();
    app.get("/admin/sms").acting_as(&staff).await.assert_not_found();
    app.get("/admin/sms/phone").acting_as(&staff).await.assert_not_found();

    Ok(())
}

fn sms_off() -> Application {
    with_module("sms", false).create()
}
