//! The newsletter module: double opt-in sign-up, unsubscribing, campaigns, sending and CSV.

use app::models::User;
use cms_module_pages::models::Page;
use app::modules::email::models::{Event, LinkCount, Send, Suppression, Template, Version};
use app::modules::email::sending::{DeliverEmail, address_hash};
use app::modules::email::starters;
use app::modules::newsletter::delivery::SendCampaignBatch;
use app::modules::newsletter::mail::ConfirmSubscriptionEmail;
use app::modules::newsletter::models::{Campaign, Subscriber, SubscriberTag, Tag};
use app::support::honeypot;
use app::testing::{set_module_setting, staff_with, sudo, with_module};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::Value;
use laravel::{mail, queue};

/// A token issued long enough ago to pass the honeypot's timing check.
fn form_token() -> String {
    let issued = laravel::now().timestamp().as_second() - 10;
    laravel::crypt::encrypt_string(&issued.to_string()).unwrap()
}

async fn manager() -> laravel::Result<User> {
    staff_with(&["admin.access", "newsletter.manage"]).await
}

/// What marketing email needs before it can go out: the starter templates and a postal address.
async fn ready_to_send() -> laravel::Result<()> {
    starters::ensure_for_site().await?;
    set_module_setting("email", "postal_address", "1 Main Street, Springfield").await
}

/// The email the queue would send for each `DeliverEmail` pushed so far.
fn deliveries(queue: &laravel::queue::QueueFake) -> Vec<DeliverEmail> {
    queue.pushed::<DeliverEmail>().iter().map(|pushed| pushed.job().clone()).collect()
}

async fn subscriber(email: &str) -> laravel::Result<Subscriber> {
    Ok(Subscriber::first_where(Subscriber::email.eq(email))
        .await?
        .expect("the subscriber exists"))
}

#[laravel::test]
async fn newsletter_1_sign_up_needs_the_confirmation_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.get("/newsletter?source=block")
        .await
        .assert_inertia()
        .component("newsletter/Show")
        .equals("source", "block")
        .has("honeypot.token");

    app.post("/newsletter/subscriptions")
        .json(json!({ "email": "Ada@Example.com", "source": "block", "form_token": form_token() }))
        .await
        .assert_redirect();

    let ada = subscriber("ada@example.com").await?;
    assert_eq!(ada.status, "pending");
    assert_eq!(ada.opt_in, "double");
    assert_eq!(ada.source, "block");
    assert_eq!(ada.locale, "en");
    mail.assert_queued_where::<ConfirmSubscriptionEmail>(|queued| {
        queued.has_to("ada@example.com")
            && queued
                .mailable()
                .url
                .ends_with(&format!("/newsletter/confirm/{}", ada.token))
    });

    // Opening the link (a mail scanner, say) only asks.
    app.get(format!("/newsletter/confirm/{}", ada.token))
        .await
        .assert_inertia()
        .component("newsletter/Confirm");
    assert_eq!(subscriber("ada@example.com").await?.status, "pending");

    app.post(format!("/newsletter/confirm/{}", ada.token)).await.assert_redirect();
    app.get(format!("/newsletter/confirm/{}", ada.token))
        .await
        .assert_inertia()
        .component("newsletter/Status")
        .equals("message", "You're subscribed. Thanks!");
    let ada = subscriber("ada@example.com").await?;
    assert_eq!(ada.status, "confirmed");
    assert!(ada.confirmed_at.is_some());

    // Signing up again doesn't say the address is known, and doesn't email a confirmed subscriber.
    app.post("/newsletter/subscriptions")
        .json(json!({ "email": "ada@example.com", "form_token": form_token() }))
        .await
        .assert_redirect();
    mail.assert_queued_times::<ConfirmSubscriptionEmail>(1);
    assert_eq!(subscriber("ada@example.com").await?.status, "confirmed");

    app.get("/newsletter/confirm/not-a-token")
        .await
        .assert_inertia()
        .equals(
            "message",
            "This link doesn't work anymore. Sign up again to get a new one.",
        );

    Ok(())
}

#[laravel::test]
async fn newsletter_2_bots_are_turned_away(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post("/newsletter/subscriptions")
        .json(json!({ "email": "bot@example.com", honeypot::FIELD: "http://spam.example", "form_token": form_token() }))
        .await
        .assert_invalid(&["form_token"]);
    app.post("/newsletter/subscriptions")
        .json(json!({ "email": "bot@example.com", "form_token": honeypot::issue()?.token }))
        .await
        .assert_invalid(&["form_token"]);
    app.post("/newsletter/subscriptions")
        .json(json!({ "email": "not an address", "form_token": form_token() }))
        .await
        .assert_invalid(&["email"]);

    assert_eq!(Subscriber::query().count().await?, 0);
    mail.assert_nothing_sent();

    Ok(())
}

/// With single opt-in a sign-up counts at once, and the consent record says so; an address that
/// unsubscribed still has to confirm, so nobody else can put it back on the list.
#[laravel::test]
async fn newsletter_19_single_opt_in_subscribes_at_once(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    set_module_setting("newsletter", "opt_in", "single").await?;
    Suppression::add(&address_hash("left@example.com"), "source:newsletter", "unsubscribed", "newsletter").await?;

    for email in ["ada@example.com", "left@example.com"] {
        app.post("/newsletter/subscriptions")
            .json(json!({ "email": email, "form_token": form_token() }))
            .await
            .assert_redirect();
    }

    let ada = subscriber("ada@example.com").await?;
    assert_eq!(ada.status, "confirmed");
    assert_eq!(ada.opt_in, "single");
    let left = subscriber("left@example.com").await?;
    assert_eq!(left.status, "pending");
    assert_eq!(left.opt_in, "double");
    mail.assert_queued_times::<ConfirmSubscriptionEmail>(1);
    mail.assert_queued_where::<ConfirmSubscriptionEmail>(|email| email.has_to("left@example.com"));

    Ok(())
}

/// An address that bounced hard or complained gets no confirmation email, and the visitor sees the
/// usual answer, so the form doesn't tell whether an address is on the list.
#[laravel::test]
async fn newsletter_15_a_suppressed_address_gets_no_confirmation(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    Suppression::add(&address_hash("gone@example.com"), "all", "bounced", "provider").await?;
    Suppression::add(&address_hash("left@example.com"), "source:newsletter", "unsubscribed", "newsletter").await?;

    for email in ["gone@example.com", "left@example.com"] {
        app.post("/newsletter/subscriptions")
            .json(json!({ "email": email, "form_token": form_token() }))
            .await
            .assert_redirect();
    }

    mail.assert_queued_times::<ConfirmSubscriptionEmail>(1);
    mail.assert_queued_where::<ConfirmSubscriptionEmail>(|email| email.has_to("left@example.com"));

    Ok(())
}

#[laravel::test]
async fn newsletter_3_one_click_unsubscribe_counts_for_the_campaign(app: Application) -> laravel::Result<()> {
    let ada = Subscriber::factory().create().await?;
    let campaign = create!(Campaign::factory() { status: "sent", last_subscriber_id: ada.id }).await?;

    app.get(format!(
        "/newsletter/unsubscribe/{}?campaign={}",
        ada.token, campaign.id
    ))
    .await
    .assert_inertia()
    .component("newsletter/Unsubscribe")
    .equals("subscribed", true);
    // Opening the link alone (a link scanner) changes nothing.
    assert_eq!(subscriber(&ada.email).await?.status, "confirmed");

    app.post(format!(
        "/newsletter/unsubscribe/{}?campaign={}",
        ada.token, campaign.id
    ))
    .form([("List-Unsubscribe", "One-Click")])
    .await
    .assert_redirect();
    let ada = subscriber(&ada.email).await?;
    assert_eq!(ada.status, "unsubscribed");
    assert!(ada.unsubscribed_at.is_some());
    assert_eq!(Campaign::find_or_fail(campaign.id).await?.unsubscribed_count, 1);
    // The email module's suppression list keeps the newsletter from reaching them, by hash.
    let suppression = Suppression::on_site().first().await?.expect("suppressed");
    assert_eq!(
        (suppression.address_hash.as_str(), suppression.scope.as_str(), suppression.reason.as_str()),
        (address_hash(&ada.email).as_str(), "source:newsletter", "unsubscribed")
    );

    // Twice is still once.
    app.post(format!(
        "/newsletter/unsubscribe/{}?campaign={}",
        ada.token, campaign.id
    ))
    .await
    .assert_redirect();
    assert_eq!(Campaign::find_or_fail(campaign.id).await?.unsubscribed_count, 1);
    app.post("/newsletter/unsubscribe/unknown").await.assert_redirect();

    // A campaign that never reached the subscriber doesn't count their unsubscribe.
    let grace = Subscriber::factory().create().await?;
    let draft = Campaign::factory().create().await?;
    app.post(format!("/newsletter/unsubscribe/{}?campaign={}", grace.token, draft.id))
        .await
        .assert_redirect();
    assert_eq!(subscriber(&grace.email).await?.status, "unsubscribed");
    assert_eq!(Campaign::find_or_fail(draft.id).await?.unsubscribed_count, 0);

    // Signing up and confirming again is new consent: the unsubscribe no longer stands.
    app.post("/newsletter/subscriptions")
        .json(json!({ "email": ada.email, "form_token": form_token() }))
        .await
        .assert_redirect();
    let again = subscriber(&ada.email).await?;
    app.post(format!("/newsletter/confirm/{}", again.token)).await.assert_redirect();
    assert_eq!(subscriber(&ada.email).await?.status, "confirmed");
    assert_eq!(
        Suppression::on_site()
            .filter(Suppression::address_hash.eq(address_hash(&ada.email)))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn newsletter_4_staff_write_preview_and_test_campaigns(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let manager = manager().await?;

    app.get("/admin/newsletter/campaigns/create")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/newsletter/Campaign")
        .satisfies("templates", |templates: Vec<Value>| {
            templates.iter().map(|template| template["key"].as_str()).collect::<Vec<_>>() == [Some("newsletter")]
        })
        .equals("tracking", json!(["off", "counts"]));

    app.post("/admin/newsletter/campaigns")
        .acting_as(&manager)
        .json(json!({ "subject": "June news", "body": "## Hello\n\nWe **shipped**.\n\n<script>x</script>", "locale": "ja", "tracking": "person" }))
        .await
        .assert_redirect();
    let campaign = Campaign::query().first().await?.expect("it was created");
    assert_eq!(campaign.locale.as_deref(), Some("ja"));
    assert_eq!(campaign.template_key.as_deref(), Some("newsletter"));
    assert_eq!(campaign.tracking, "counts", "a campaign never tracks more than the site allows");
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "newsletter.campaign_created", "subject_id": campaign.id }),
    )
    .await;

    Subscriber::factory().create().await?;
    create!(Subscriber::factory() { locale: "ja" }).await?;
    create!(Subscriber::factory() { locale: "ja", status: "pending" }).await?;

    app.get(format!("/admin/newsletter/campaigns/{}", campaign.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/newsletter/Preview")
        .equals("audience", 1)
        .satisfies("html", |html: String| {
            html.contains("<strong>shipped</strong>") && !html.contains("<script")
        })
        .satisfies("previews", |previews: Vec<Value>| {
            previews.len() == 1
                && previews[0]["locale"] == "ja"
                && previews[0]["html"].as_str().is_some_and(|html| html.contains("<strong>shipped</strong>"))
        })
        .equals("postalAddress", false)
        // The sender domain's DNS is looked up after the page is drawn.
        .deferred("default", &["senderDomain"]);

    // Marketing email needs the postal address first.
    app.post(format!("/admin/newsletter/campaigns/{}/test", campaign.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    queue.assert_nothing_pushed();

    set_module_setting("email", "postal_address", "1 Main Street").await?;
    app.post(format!("/admin/newsletter/campaigns/{}/test", campaign.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    let tests = deliveries(&queue);
    assert_eq!(tests.len(), 1);
    assert_eq!(tests[0].to, manager.email);
    assert_eq!(tests[0].subject, "[Test] June news");
    assert!(!tests[0].html.contains("/email/o/"), "tests aren't tracked");

    app.post("/admin/newsletter/campaigns")
        .acting_as(&manager)
        .json(json!({ "subject": "", "body": "", "locale": "xx" }))
        .await
        .assert_invalid(&["subject", "body"]);
    app.post("/admin/newsletter/campaigns")
        .acting_as(&manager)
        .json(json!({ "subject": "Hi", "body": "Hi", "template": "message" }))
        .await
        .assert_invalid(&["template"]);

    Ok(())
}

#[laravel::test]
async fn newsletter_5_sending_queues_batches_to_confirmed_subscribers(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let manager = manager().await?;
    ready_to_send().await?;
    let campaign = create!(Campaign::factory() { locale: Some("en".to_owned()) }).await?;
    Subscriber::factory().count(2).create().await?;
    create!(Subscriber::factory() { locale: "ja" }).await?;

    app.post(format!("/admin/newsletter/campaigns/{}/delivery", campaign.id))
        .acting_as(&manager)
        .await
        .assert_redirect();

    let campaign = Campaign::find_or_fail(campaign.id).await?;
    assert_eq!(campaign.status, "sending");
    assert_eq!(campaign.recipients, 2);
    queue.assert_pushed_where::<SendCampaignBatch>(|job| job.campaign_id == campaign.id && job.run == campaign.run);
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "newsletter.campaign_sent", "subject_id": campaign.id }),
    )
    .await;

    // A sent campaign is no longer a draft: no second send, no edits.
    app.post(format!("/admin/newsletter/campaigns/{}/delivery", campaign.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    queue.assert_pushed_times::<SendCampaignBatch>(1);
    app.get(format!("/admin/newsletter/campaigns/{}/edit", campaign.id))
        .acting_as(&manager)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn newsletter_6_a_batch_emails_each_subscriber_with_their_own_link(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    ready_to_send().await?;
    let campaign = create!(Campaign::factory() { status: "sending", locale: Some("en".to_owned()) }).await?;
    let first = Subscriber::factory().create().await?;
    let second = Subscriber::factory().create().await?;
    create!(Subscriber::factory() { locale: "ja" }).await?;
    create!(Subscriber::factory() { status: "unsubscribed" }).await?;

    app.job(SendCampaignBatch {
        campaign_id: campaign.id,
        run: campaign.run,
    })
    .await
    .assert_succeeded();

    let sent = deliveries(&queue);
    assert_eq!(sent.len(), 2);
    for subscriber in [&first, &second] {
        let email = sent.iter().find(|email| email.to == subscriber.email).expect("emailed");
        let link = format!("/newsletter/unsubscribe/{}?campaign={}", subscriber.token, campaign.id);
        assert!(email.unsubscribe_url.as_deref().is_some_and(|url| url.ends_with(&link)));
        assert_eq!(email.subject, campaign.subject);
        assert!(email.html.contains("<strong>three</strong>") && email.html.contains(&link));
        assert!(email.html.contains("1 Main Street"), "marketing email shows the postal address");
    }
    assert_eq!(
        Send::query()
            .filter(Send::reference.eq(campaign.reference()))
            .count()
            .await?,
        2
    );
    let campaign = Campaign::find_or_fail(campaign.id).await?;
    assert_eq!(campaign.status, "sent");
    assert!(campaign.finished_at.is_some());
    // The list was shorter than a batch, so there's no next one.
    queue.assert_pushed_times::<SendCampaignBatch>(0);

    Ok(())
}

/// The done-when of the plan's step 4: a campaign scheduled for a tagged audience goes out at its
/// time in batches and skips suppressed addresses; pausing and resuming sends nobody twice; its
/// counts show; and with tracking on counts only, nothing is kept about who.
#[laravel::test(app = two_a_minute)]
async fn newsletter_12_a_scheduled_campaign_goes_to_its_audience_in_batches(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let manager = manager().await?;
    ready_to_send().await?;
    let mut tagged = Vec::new();
    for _ in 0..4 {
        let subscriber = Subscriber::factory().create().await?;
        Tag::add(&subscriber, &["Members".to_owned()]).await?;
        tagged.push(subscriber);
    }
    Subscriber::factory().create().await?;
    Suppression::add(&address_hash(&tagged[1].email), "all", "bounced", "postmark").await?;
    let members = Tag::on_site().first().await?.expect("tagged");

    app.post("/admin/newsletter/audience-count")
        .acting_as(&manager)
        .json(json!({ "audience": { "tags": [members.id] } }))
        .await
        .assert_ok()
        .assert_json_path("count", 4);

    app.post("/admin/newsletter/campaigns")
        .acting_as(&manager)
        .json(json!({
            "subject": "Members only",
            "body": "See [the site](https://example.com/news) or [elsewhere](https://elsewhere.test/).",
            "audience": { "tags": [members.id] },
            "tracking": "counts",
        }))
        .await
        .assert_redirect();
    let campaign = Campaign::query().first().await?.expect("saved");

    let at = laravel::now() + 1.hours();
    app.post(format!("/admin/newsletter/campaigns/{}/delivery", campaign.id))
        .acting_as(&manager)
        .json(json!({ "send_at": at.timestamp().to_string() }))
        .await
        .assert_redirect();
    let mut campaign = Campaign::find_or_fail(campaign.id).await?;
    assert_eq!(campaign.status, "scheduled");

    // Not yet.
    app.command("newsletter:send-scheduled").await.assert_successful();
    queue.assert_pushed_times::<SendCampaignBatch>(0);

    update!(campaign { scheduled_at: Some((laravel::now() - 1.minutes()).timestamp()) }).await?;
    app.command("newsletter:send-scheduled").await.assert_successful();
    let campaign = Campaign::find_or_fail(campaign.id).await?;
    assert_eq!((campaign.status.as_str(), campaign.recipients), ("sending", 4));

    // Two a minute: the first batch reaches two subscribers, one of them suppressed.
    let batch = |run| SendCampaignBatch { campaign_id: campaign.id, run };
    app.job(batch(campaign.run)).await.assert_succeeded();
    assert_eq!(deliveries(&queue).len(), 1);
    queue.assert_pushed_times::<SendCampaignBatch>(2);

    // Paused, the next batch does nothing; resumed, a new run carries on after the last reached.
    app.post(format!("/admin/newsletter/campaigns/{}/pause", campaign.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    app.job(batch(campaign.run)).await.assert_succeeded();
    assert_eq!(deliveries(&queue).len(), 1);
    app.delete(format!("/admin/newsletter/campaigns/{}/pause", campaign.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    let resumed = Campaign::find_or_fail(campaign.id).await?;
    assert_eq!((resumed.status.as_str(), resumed.run), ("sending", campaign.run + 1));
    // A batch of the old run, still in the queue, stops.
    app.job(batch(campaign.run)).await.assert_succeeded();
    assert_eq!(deliveries(&queue).len(), 1);
    // Even if the run had gone wrong and started over, nobody is emailed twice.
    let mut rewound = resumed.clone();
    update!(rewound { last_subscriber_id: 0 }).await?;
    // The rest, and a last batch that finds nobody left.
    for _ in 0..3 {
        app.job(batch(resumed.run)).await.assert_succeeded();
    }

    let sent = deliveries(&queue);
    let mut to: Vec<&str> = sent.iter().map(|email| email.to.as_str()).collect();
    to.sort();
    let mut expected = vec![tagged[0].email.as_str(), tagged[2].email.as_str(), tagged[3].email.as_str()];
    expected.sort();
    assert_eq!(to, expected, "the tagged, unsuppressed subscribers, once each");
    assert_eq!(Campaign::find_or_fail(campaign.id).await?.status, "sent");

    // Counts only: opens and clicks are counted through signed links, and nothing about who.
    let html = &sent[0].html;
    let open = between(html, "/email/o/", "\"");
    let click = between(html, "/email/c/", "\"");
    assert!(!html.contains("href=\"https://elsewhere.test/\""), "links go through the click address");
    app.get(format!("/email/o/{open}"))
        .await
        .assert_ok()
        .assert_header("content-type", "image/gif");
    app.get(format!("/email/c/{click}")).await.assert_redirect();
    app.get(format!("/email/c/{}x", &click[..click.len() - 1])).await.assert_not_found();
    let (opens, clicks, _) = LinkCount::of(&campaign.reference()).await?;
    assert_eq!((opens, clicks), (1, 1));
    assert_eq!(Event::query().count().await?, 0, "counts only keeps nothing about who");

    app.get(format!("/admin/newsletter/campaigns/{}", campaign.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("counts.queued", 3)
        .equals("counts.suppressed", 1)
        .equals("counts.opens", 1)
        .equals("counts.clicks", 1);

    Ok(())
}

fn two_a_minute() -> Application {
    app::testing::configure().with_env("NEWSLETTER_PER_MINUTE", "2").create()
}

/// The token after `start` in `html`, up to `end`.
fn between<'a>(html: &'a str, start: &str, end: &str) -> &'a str {
    let from = html.find(start).expect("present") + start.len();
    let length = html[from..].find(end).expect("ends");
    &html[from..from + length]
}

/// Per person keeps who opened; UTM tags go on links to the site; too many bounces pause the
/// campaign until staff resume it anyway; cancelling stops it for good.
#[laravel::test]
async fn newsletter_13_tracking_per_person_utm_tags_and_the_safety_stop(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let manager = manager().await?;
    ready_to_send().await?;
    set_module_setting("email", "tracking", "person").await?;
    let ada = Subscriber::factory().create().await?;
    let site = app::support::sites::url_of(1).await?;
    let campaign = create!(Campaign::factory() {
        status: "sending",
        tracking: "person",
        utm: true,
        subject: "June news",
        body: format!("[Read it]({site}/news)"),
    })
    .await?;

    app.job(SendCampaignBatch { campaign_id: campaign.id, run: 0 }).await.assert_succeeded();
    let sent = deliveries(&queue);
    let open = between(&sent[0].html, "/email/o/", "\"");
    let click = between(&sent[0].html, "/email/c/", "\"");
    let redirect = app.get(format!("/email/c/{click}")).await;
    redirect.assert_redirect_to(format!("{site}/news?utm_source=newsletter&utm_medium=email&utm_campaign=june-news"));
    app.get(format!("/email/o/{open}")).await.assert_ok();
    let events = Event::query().order_by(Event::id.asc()).get().await?;
    assert_eq!(
        events.iter().map(|event| event.kind.as_str()).collect::<Vec<_>>(),
        ["click", "open"]
    );
    let send = Send::query().first().await?.expect("logged");
    assert_eq!(send.address_hash, address_hash(&ada.email));
    assert!(events.iter().all(|event| event.send_id == send.id));

    // 500 sent and 30 bounced is 6%, over the 5 in 100 the site allows.
    let stopped = create!(Campaign::factory() { status: "sending" }).await?;
    for index in 0..500 {
        create!(Send {
            source: "newsletter",
            template_id: None::<u64>,
            version_id: None::<u64>,
            user_id: None::<u64>,
            address_hash: format!("{index:064}"),
            kind: "marketing",
            status: if index < 30 { "bounced" } else { "sent" },
            error: None::<String>,
            provider_message_id: None::<String>,
            reference: Some(stopped.reference()),
            sent_at: None::<laravel::time::Timestamp>,
        })
        .await?;
    }
    app.job(SendCampaignBatch { campaign_id: stopped.id, run: 0 }).await.assert_succeeded();
    let paused = Campaign::find_or_fail(stopped.id).await?;
    assert_eq!((paused.status.as_str(), paused.pause_reason.as_str()), ("paused", "bounces"));
    assert_eq!((paused.sent_count, paused.bounced_count), (500, 30));
    assert_eq!(deliveries(&queue).len(), 1, "nothing more went out");

    app.delete(format!("/admin/newsletter/campaigns/{}/pause", stopped.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    let resumed = Campaign::find_or_fail(stopped.id).await?;
    assert!(resumed.ignore_stops);
    app.job(SendCampaignBatch { campaign_id: stopped.id, run: resumed.run }).await.assert_succeeded();
    assert_eq!(Campaign::find_or_fail(stopped.id).await?.status, "sent", "resumed anyway, it carries on");

    let cancelled = create!(Campaign::factory() { status: "paused" }).await?;
    app.delete(format!("/admin/newsletter/campaigns/{}/delivery", cancelled.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    assert_eq!(Campaign::find_or_fail(cancelled.id).await?.status, "cancelled");
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "newsletter.campaign_cancelled", "subject_id": cancelled.id }),
    )
    .await;

    Ok(())
}

/// Tags come from staff, CSV imports and sign-up blocks, and go with the subscriber.
#[laravel::test]
async fn newsletter_14_subscribers_have_tags(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let ada = Subscriber::factory().create().await?;

    app.put(format!("/admin/newsletter/subscribers/{}/tags", ada.id))
        .acting_as(&manager)
        .json(json!({ "tags": ["Members", " Beta "] }))
        .await
        .assert_redirect();
    assert_eq!(Tag::names_of(&ada).await?, ["Beta", "Members"]);
    let beta = Tag::on_site().filter(Tag::name.eq("Beta")).first().await?.expect("made");
    app.get(format!("/admin/newsletter?tag={}", beta.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("subscribers.total", 1)
        .equals(&format!("tagsOf.{}", ada.id), json!(["Beta", "Members"]));

    // Taking a tag off the last subscriber who had it deletes it.
    app.put(format!("/admin/newsletter/subscribers/{}/tags", ada.id))
        .acting_as(&manager)
        .json(json!({ "tags": ["Members"] }))
        .await
        .assert_redirect();
    assert_eq!(Tag::on_site().count().await?, 1);

    // A sign-up block's tag applies only if the site has it, so visitors can't make tags.
    app.post("/newsletter/subscriptions")
        .json(json!({ "email": "grace@example.com", "source": "block", "tag": "Members", "form_token": form_token() }))
        .await
        .assert_redirect();
    app.post("/newsletter/subscriptions")
        .json(json!({ "email": "linus@example.com", "source": "block", "tag": "Spam", "form_token": form_token() }))
        .await
        .assert_redirect();
    assert_eq!(Tag::names_of(&subscriber("grace@example.com").await?).await?, ["Members"]);
    assert!(Tag::names_of(&subscriber("linus@example.com").await?).await?.is_empty());
    assert_eq!(Tag::on_site().count().await?, 1);

    app.delete(format!("/admin/newsletter/subscribers/{}", ada.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    assert_eq!(
        SubscriberTag::query()
            .filter(SubscriberTag::subscriber_id.eq(ada.id))
            .count()
            .await?,
        0
    );

    Ok(())
}

#[laravel::test]
async fn newsletter_7_csv_import_and_export_need_their_own_permission(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let exporter = staff_with(&["admin.access", "newsletter.manage", "newsletter.export"]).await?;
    create!(Subscriber::factory() { email: "=cmd@example.com" }).await?;

    app.get("/admin/newsletter/subscribers/export")
        .acting_as(&manager)
        .await
        .assert_forbidden();
    app.post("/admin/newsletter/subscribers/import")
        .acting_as(&manager)
        .attach(
            "file",
            Attachment::from_data(b"email\nnew@example.com\n".to_vec(), "list.csv"),
        )
        .await
        .assert_forbidden();

    let csv = app
        .get("/admin/newsletter/subscribers/export")
        .acting_as(&exporter)
        .await
        .text();
    assert!(csv.starts_with("email,locale,status,source,consented_at"));
    assert!(csv.contains("'=cmd@example.com,en,confirmed"));

    app.post("/admin/newsletter/subscribers/import")
        .acting_as(&exporter)
        .attach(
            "file",
            Attachment::from_data(
                b"Email,Locale,Status,Tags\nnew@example.com,ja,confirmed,Members|Beta\n=cmd@example.com,en,confirmed\nbroken,en,\n\"other@example.com\",xx,\n".to_vec(),
                "list.csv",
            ),
        )
        .await
        .assert_redirect();

    let new = subscriber("new@example.com").await?;
    assert_eq!(
        (new.locale.as_str(), new.status.as_str(), new.source.as_str()),
        ("ja", "confirmed", "import")
    );
    assert_eq!(Tag::names_of(&new).await?, ["Beta", "Members"]);
    let other = subscriber("other@example.com").await?;
    assert_eq!((other.locale.as_str(), other.status.as_str()), ("en", "pending"));
    assert_eq!(Subscriber::query().count().await?, 3);
    app.assert_database_has("audit_logs", json!({ "event": "newsletter.imported" }))
        .await;
    app.assert_database_has("audit_logs", json!({ "event": "newsletter.exported" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn newsletter_8_only_staff_with_the_permission_see_the_list(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;
    let admin = User::factory().admin().with_two_factor().create().await?;
    let ada = Subscriber::factory().create().await?;

    app.get("/admin/newsletter").await.assert_redirect_to("/login");
    for user in [&editor, &customer] {
        app.get("/admin/newsletter").acting_as(user).await.assert_forbidden();
        app.get("/admin/newsletter/campaigns")
            .acting_as(user)
            .await
            .assert_forbidden();
    }
    app.get("/admin/newsletter?status=confirmed")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/newsletter/Subscribers")
        .equals("subscribers.data.0.email", ada.email.as_str())
        .equals("counts.confirmed", 1)
        .missing("subscribers.data.0.token");

    app.delete(format!("/admin/newsletter/subscribers/{}", ada.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(Subscriber::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn newsletter_9_a_block_links_to_the_sign_up(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() {
        slug: "about",
        body: "```newsletter\ntext: Monthly <b>news</b>.\nbutton: Subscribe\n```",
    })
    .await?;

    app.get("/pages/about")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(r#"<p class="newsletter-block-text">Monthly &lt;b&gt;news&lt;/b&gt;.</p>"#)
                && html.contains(r#"href="/newsletter?source=block""#)
        });

    Ok(())
}

#[laravel::test(app = newsletter_off)]
async fn newsletter_10_the_module_can_be_switched_off(app: Application) {
    app.get("/newsletter").await.assert_not_found();
    app.get("/admin/newsletter").await.assert_not_found();
}

fn newsletter_off() -> Application {
    with_module("newsletter", false).create()
}

/// GDPR-1 and GDPR-2 through `AccountHooks::personal_data` and `AccountHooks::forget`: a person's subscription
/// is in their export, and deleting their account takes their address off the list.
#[cfg(module = "accounts")]
#[laravel::test]
async fn the_subscription_is_in_the_data_export_and_goes_with_the_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", password: "Correct-Horse-42" }).await?;
    let subscription = create!(Subscriber::factory() { email: "ada@example.com" }).await?;
    Subscriber::factory().create().await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["modules"]["newsletter"]["status"], "confirmed");
    assert!(
        !response.text().contains(&subscription.token),
        "the export leaves out the unsubscribe secret"
    );

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "Correct-Horse-42")])
        .await
        .assert_redirect_to("/");

    assert!(Subscriber::first_where(Subscriber::email.eq("ada@example.com")).await?.is_none());
    assert_eq!(Subscriber::query().count().await?, 1);

    Ok(())
}

/// The assistant reads the numbers and writes drafts, through the admin's rules; nothing sends.
#[laravel::test]
async fn newsletter_tools_count_and_draft_but_never_send(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    Subscriber::factory().create().await?;
    create!(Subscriber::factory() { locale: "ja", status: "pending" }).await?;

    let staff = staff_with(&["admin.access"]).await?;
    assert!(
        app::tools::call(&staff, &config, true, "newsletter_overview", json!({}))
            .await
            .is_err()
    );

    let manager = manager().await?;
    let tools = app::tools::offered(&manager, &config, true).await?;
    assert!(tools.iter().all(|tool| !tool.name.contains("send")));

    let overview = app::tools::call(&manager, &config, false, "newsletter_overview", json!({}))
        .await
        .unwrap();
    assert_eq!(overview["subscribers"]["confirmed"], 1);
    assert_eq!(overview["subscribers_by_language"]["ja"]["pending"], 1);

    let refused = app::tools::call(
        &manager,
        &config,
        true,
        "newsletter_campaign_draft",
        json!({ "subject": "June", "body": "Hi", "locale": "xx" }),
    )
    .await
    .unwrap_err();
    assert!(refused.starts_with("That wasn't saved. locale:"), "{refused}");
    let refused = app::tools::call(&manager, &config, true, "newsletter_campaign_draft", json!({ "subject": "", "body": "Hi" }))
        .await
        .unwrap_err();
    assert!(refused.starts_with("That wasn't saved. subject:"), "{refused}");
    assert_eq!(Campaign::query().count().await?, 0);

    let drafted = app::tools::call(
        &manager,
        &config,
        true,
        "newsletter_campaign_draft",
        json!({ "subject": " June news ", "body": "## Hello", "locale": "ja" }),
    )
    .await
    .unwrap();
    let campaign = Campaign::find_or_fail(drafted["id"].as_u64().unwrap()).await?;
    assert_eq!(
        (campaign.subject.as_str(), campaign.status.as_str(), campaign.locale.as_deref()),
        ("June news", "draft", Some("ja"))
    );
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "newsletter.campaign_created", "subject_id": campaign.id, "actor_id": manager.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn newsletter_11_each_site_has_its_own_list(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let queue = queue::fake();
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    create!(Subscriber::factory() { email: "ada@example.com", status: "confirmed" }).await?;

    // The same address signs up on the shop as a new subscriber, with links to the shop.
    app.post("/newsletter/subscriptions")
        .header("host", "shop.test")
        .json(json!({ "email": "ada@example.com", "form_token": form_token() }))
        .await
        .assert_redirect();
    let mut on_shop = Subscriber::query()
        .filter(Subscriber::site_id.eq(shop.id))
        .first()
        .await?
        .expect("a subscriber on the shop");
    assert_eq!(on_shop.status, "pending");
    mail.assert_queued_where::<ConfirmSubscriptionEmail>(|queued| {
        queued.mailable().url.ends_with(&format!("://shop.test/newsletter/confirm/{}", on_shop.token))
    });

    // A shop campaign goes to the shop's list only.
    app::support::sites::enter(shop.id);
    ready_to_send().await?;
    app::support::sites::leave();
    let campaign = create!(Campaign::factory() { status: "sending", site_id: shop.id }).await?;
    laravel::model::update!(on_shop { status: "confirmed" }).await?;
    app.job(SendCampaignBatch { campaign_id: campaign.id, run: 0 }).await.assert_succeeded();
    let sent = deliveries(&queue);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].unsubscribe_url.as_deref().is_some_and(|url| url.contains("://shop.test/newsletter/unsubscribe/")));

    // The main site's admin doesn't reach the shop's subscriber.
    app.delete(format!("/admin/newsletter/subscribers/{}", on_shop.id))
        .acting_as(&manager().await?)
        .await
        .assert_not_found();

    Ok(())
}

/// An audience saved in the campaign editor comes back in every campaign's editor; saving under
/// the same name replaces it, and only the site's own tags are kept.
#[laravel::test]
async fn newsletter_16_audiences_are_saved_to_reuse(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let vip = Tag::named("VIP").await?.expect("made");
    let save = |body: Value| app.post("/admin/newsletter/audiences").acting_as(&manager).json(body);

    save(json!({ "name": "VIPs", "locale": "en", "audience": { "tags": [vip.id, 999] } }))
        .await
        .assert_redirect();
    save(json!({ "name": "Nobody", "locale": "xx" })).await.assert_invalid(&["locale"]);
    save(json!({ "name": "" })).await.assert_invalid(&["name"]);

    app.get("/admin/newsletter/campaigns/create")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("audiences.0.name", "VIPs")
        .equals("audiences.0.locale", "en")
        .equals("audiences.0.audience.tags", json!([vip.id]));

    save(json!({ "name": "VIPs", "audience": { "sources": ["block"] } }))
        .await
        .assert_redirect();
    let page = app.get("/admin/newsletter/campaigns/create").acting_as(&manager).await;
    page.assert_inertia()
        .equals("audiences.0.locale", Value::Null)
        .equals("audiences.0.audience.tags", json!([]))
        .satisfies("audiences", |audiences: Vec<Value>| audiences.len() == 1);
    app.assert_database_has("audit_logs", json!({ "event": "newsletter.audience_saved" })).await;

    let saved: Vec<u64> = laravel::db::table("newsletter_audiences").pluck("id").await?;
    app.delete(format!("/admin/newsletter/audiences/{}", saved[0]))
        .acting_as(&manager)
        .await
        .assert_redirect();
    app.assert_database_missing("newsletter_audiences", json!({ "name": "VIPs" })).await;

    Ok(())
}

/// With **Offer the newsletter to members** on, the sign-up form offers it unticked; ticking it
/// subscribes once the address is confirmed, and the profile page switches it on and off.
#[cfg(module = "accounts")]
#[laravel::test]
async fn newsletter_17_members_opt_in_from_their_account(app: Application) -> laravel::Result<()> {
    set_module_setting("newsletter", "offer_members", "1").await?;
    let mail = mail::fake();
    let password = "Correct-Horse-42";

    app.get("/register")
        .await
        .assert_inertia()
        .equals("choices.0.key", "newsletter.news")
        .equals("choices.0.on", false);

    app.post("/register")
        .json(json!({
            "name": "Ada",
            "email": "ada@example.com",
            "password": password,
            "password_confirmation": password,
            "form_token": form_token(),
            "choices": ["newsletter.news"],
        }))
        .await
        .assert_redirect_to("/dashboard");
    let pending = subscriber("ada@example.com").await?;
    assert_eq!((pending.status.as_str(), pending.source.as_str()), ("pending", "account"));
    // The account's own confirmation proves the address, so the newsletter sends none of its own.
    mail.assert_queued_times::<ConfirmSubscriptionEmail>(0);

    let mut user = User::query().filter(User::email.eq("ada@example.com")).first().await?.unwrap();
    app::events::EmailVerified { user_id: user.id }.dispatch().await?;
    assert_eq!(subscriber("ada@example.com").await?.status, "confirmed");

    update!(user { email_verified_at: Some(laravel::now().timestamp()) }).await?;
    app.get("/settings/profile")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("choices.0.on", true);

    let choose = |on: Value| app.put("/settings/account-choices").acting_as(&user).json(json!({ "on": on }));
    choose(json!([])).await.assert_redirect();
    assert_eq!(subscriber("ada@example.com").await?.status, "unsubscribed");
    assert_eq!(Suppression::on_site().count().await?, 1);

    choose(json!(["newsletter.news"])).await.assert_redirect();
    assert_eq!(subscriber("ada@example.com").await?.status, "confirmed");
    assert_eq!(Suppression::on_site().count().await?, 0);

    Ok(())
}

/// Off (the default), nothing is offered and a ticked choice sent anyway changes nothing.
#[cfg(module = "accounts")]
#[laravel::test]
async fn newsletter_17_the_opt_in_is_off_by_default(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/settings/profile").acting_as(&user).await.assert_inertia().equals("choices", json!([]));
    app.put("/settings/account-choices")
        .acting_as(&user)
        .json(json!({ "on": ["newsletter.news"] }))
        .await
        .assert_redirect();
    assert_eq!(Subscriber::on_site().count().await?, 0);

    Ok(())
}

fn without_email_verification() -> Application {
    app::testing::configure()
        .with_env("REQUIRE_EMAIL_VERIFICATION", "false")
        .create()
}

/// A site that doesn't confirm members' addresses: the newsletter's own confirmation email does.
#[cfg(module = "accounts")]
#[laravel::test(app = without_email_verification)]
async fn newsletter_17_unconfirmed_members_get_the_confirmation_link(app: Application) -> laravel::Result<()> {
    set_module_setting("newsletter", "offer_members", "1").await?;
    let mail = mail::fake();
    let mut user = User::factory().create().await?;
    update!(user { email_verified_at: None::<laravel::time::Timestamp> }).await?;

    app.put("/settings/account-choices")
        .acting_as(&user)
        .json(json!({ "on": ["newsletter.news"] }))
        .await
        .assert_redirect();

    assert_eq!(subscriber(&user.email).await?.status, "pending");
    mail.assert_queued_where::<ConfirmSubscriptionEmail>(|queued| queued.has_to(&user.email));

    Ok(())
}

const MJML_CAMPAIGN: &str = r#"<mjml><mj-body><mj-section><mj-column>
<mj-text>Our own layout for {{ subject }}</mj-text>
<mj-button href="{{ unsubscribe_url }}">Unsubscribe</mj-button>
</mj-column></mj-section></mj-body></mjml>"#;

/// A campaign written in MJML is the whole email: it must compile and keep the unsubscribe link,
/// and it goes out as written, through its template's kind and log.
#[laravel::test]
async fn newsletter_18_campaigns_can_be_written_in_mjml(app: Application) -> laravel::Result<()> {
    ready_to_send().await?;
    let queue = queue::fake();
    let manager = manager().await?;
    let save = |body: &str| {
        app.post("/admin/newsletter/campaigns")
            .acting_as(&manager)
            .json(json!({ "subject": "Spring", "body": body, "format": "mjml" }))
    };

    save("<mjml><mj-body><mj-text>No way out</mj-text></mj-body></mjml>")
        .await
        .assert_invalid(&["body"]);
    save("<mjml><mj-body><mj-section>{{ unsubscribe_url }}")
        .await
        .assert_invalid(&["body"]);
    save(MJML_CAMPAIGN).await.assert_redirect();
    let campaign = Campaign::query().first().await?.expect("it was created");
    assert_eq!(campaign.format, "mjml");

    app.get(format!("/admin/newsletter/campaigns/{}", campaign.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .satisfies("previews.0.html", |html: String| html.contains("Our own layout for Spring"));

    app.post(format!("/admin/newsletter/campaigns/{}/test", campaign.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    let sent = deliveries(&queue);
    assert_eq!(sent.len(), 1);
    assert!(sent[0].html.contains("Our own layout for Spring"));
    assert!(sent[0].html.contains("/newsletter/unsubscribe/test"));

    // Switching the editor to MJML starts from the template with the Markdown in it.
    app.post("/admin/newsletter/campaign-mjml")
        .acting_as(&manager)
        .json(json!({ "template": "newsletter", "body": "We **shipped**." }))
        .await
        .assert_ok()
        .assert_json_path_where("mjml", |mjml: String| {
            mjml.contains("<strong>shipped</strong>") && !mjml.contains("{{ content }}")
        });

    Ok(())
}

/// A campaign kept as a template becomes a marketing template of the email module, under a key
/// made from its name. Markdown campaigns can't use it: it has no {{ content }}.
#[laravel::test]
async fn newsletter_18_a_campaign_is_kept_as_a_template(app: Application) -> laravel::Result<()> {
    ready_to_send().await?;
    let manager = manager().await?;
    let campaign = Campaign::factory().create().await?;
    let keep = |name: &str| {
        app.post(format!("/admin/newsletter/campaigns/{}/template", campaign.id))
            .acting_as(&manager)
            .json(json!({ "name": name }))
    };

    keep("Spring sale").await.assert_redirect();
    keep("Spring sale").await.assert_redirect();
    keep("").await.assert_invalid(&["name"]);

    let mut kept: Vec<String> = Template::on_site().pluck(Template::key).await?;
    kept.retain(|key| key.starts_with("spring-sale"));
    kept.sort();
    assert_eq!(kept, ["spring-sale", "spring-sale-2"]);
    let newest = Version::query().order_by(Version::id.desc()).first().await?.expect("saved");
    assert!(newest.mjml.contains("<strong>three</strong>"), "the campaign's text is in it");

    app.post("/admin/newsletter/campaigns")
        .acting_as(&manager)
        .json(json!({ "subject": "Hi", "body": "Hi", "template": "spring-sale" }))
        .await
        .assert_invalid(&["template"]);

    Ok(())
}

/// Confirming and unsubscribing are announced for plugins, the subscriber as a person.
#[laravel::test]
async fn newsletter_confirming_and_unsubscribing_are_announced_for_plugins(app: Application) -> laravel::Result<()> {
    let ada = create!(Subscriber::factory() { email: "ada@example.com", locale: "ja", status: "pending" }).await?;
    let events = laravel::event::fake();
    app.post(format!("/newsletter/confirm/{}", ada.token)).await.assert_redirect();
    app.post(format!("/newsletter/unsubscribe/{}", ada.token))
        .form([("List-Unsubscribe", "One-Click")])
        .await
        .assert_redirect();
    for name in ["newsletter.confirmed", "newsletter.unsubscribed"] {
        events.assert_dispatched_where::<app::events::Announced>(|event| {
            event.name == name
                && event.data["id"] == ada.id
                && event.data["locale"] == "ja"
                && event.people == [("subscriber", app::events::Person::Address("ada@example.com".into()))]
        });
    }
    Ok(())
}

/// Other code, such as plugins, may send a marketing template to the newsletter's audiences: each
/// confirmed subscriber in it gets it in their language, with their own unsubscribe link.
#[laravel::test]
async fn newsletter_audiences_take_template_email_from_other_modules(app: Application) -> laravel::Result<()> {
    use app::modules::newsletter::audiences::SendToAudience;
    use app::support::template_mail::{self, TemplateMail, To};

    ready_to_send().await?;
    let ada = create!(Subscriber::factory() { email: "ada@example.com", locale: "en" }).await?;
    create!(Subscriber::factory() { email: "grace@example.com", locale: "ja" }).await?;
    create!(Subscriber::factory() { email: "pending@example.com", status: "pending" }).await?;

    let audiences = template_mail::audiences().await?;
    let size = |key: &str| audiences.iter().find(|audience| audience.key == key).map(|audience| audience.size);
    assert_eq!((size("newsletter"), size("newsletter:en")), (Some(2), Some(1)));
    let templates = template_mail::templates().await?;
    assert!(templates.iter().any(|template| template.key == "newsletter" && template.marketing));
    assert!(!templates.iter().any(|template| template.key.starts_with("core.")));

    let queue = queue::fake();
    let mail = TemplateMail {
        to: To::Audience("newsletter:en".into()),
        template: "newsletter".into(),
        data: json!({ "content": "Hello" }),
        locale: None,
        source: "plugin:test".into(),
    };
    assert_eq!(template_mail::send(&mail).await?, Some(1));
    let job = queue.pushed::<SendToAudience>()[0].job().audience.clone();
    assert_eq!(job, "newsletter:en");
    app.job(SendToAudience {
        site_id: ada.site_id,
        audience: job,
        template: "newsletter".into(),
        data: json!({ "content": "Hello" }).to_string(),
        source: "plugin:test".into(),
        reference: "plugin:test:1".into(),
        after: 0,
    })
    .await
    .assert_succeeded();
    let sent = deliveries(&queue);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "ada@example.com");
    assert!(sent[0].unsubscribe_url.as_deref().unwrap_or_default().contains(&ada.token));
    assert_eq!(
        template_mail::send(&TemplateMail { to: To::Audience("newsletter:xx".into()), ..mail }).await?,
        None
    );
    Ok(())
}
