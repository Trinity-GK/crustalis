//! The notifications module: who gets a notice, where, in which language, and each person's choices.

use app::events::PasswordChanged;
#[cfg(module = "pages")]
use cms_module_pages::events::PageWentLive;
use app::models::{Permission, User};
#[cfg(module = "pages")]
use cms_module_pages::models::{Page, PageChange};
use app::modules::AccountHooks;
use app::modules::comments::mail::NewCommentEmail;
use app::modules::comments::models::Comment;
use app::modules::notifications::MODULE;
use app::modules::notifications::delivery::{DigestEmail, NoticeEmail, NotificationsChanged};
use app::modules::notifications::models::{DigestItem, Notification, NotificationChoice};
use app::notices::{self, Audience, Notice};
use app::testing::{staff_with, with_module};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::http::client;
use laravel::{broadcast, mail};

fn change(title: &str) -> Notice {
    Notice::new(
        notices::CHANGE_PROPOSED,
        Audience::Permission(Permission::Module("pages.publish")),
        "A change to “:title” waits for review",
    )
    .with("title", title)
    .link("/admin/pages/1/edit")
}

async fn new_publisher() -> laravel::Result<User> {
    staff_with(&["admin.access", "pages.view", "pages.publish"]).await
}

async fn notifications_of(user: &User) -> laravel::Result<Vec<Notification>> {
    Notification::query()
        .filter(Notification::user_id.eq(user.id))
        .get()
        .await
}

#[laravel::test]
async fn notifications_1_staff_who_may_act_get_it_in_the_app_and_by_email(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let broadcasts = broadcast::fake();
    let publisher = new_publisher().await?;
    let author = new_publisher().await?;
    let viewer = staff_with(&["admin.access", "pages.view"]).await?;

    notices::send(change("About").by(Some(author.id))).await;

    let mine = notifications_of(&publisher).await?;
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].view("en").text, "A change to “About” waits for review");
    // Whoever proposed it, and staff who can't publish, hear nothing.
    assert!(notifications_of(&author).await?.is_empty());
    assert!(notifications_of(&viewer).await?.is_empty());

    mail.assert_queued_times::<NoticeEmail>(1);
    mail.assert_queued_where::<NoticeEmail>(|queued| {
        queued.has_to(&publisher.email)
            && queued.mailable().text == "A change to “About” waits for review"
            && queued.mailable().url.as_deref().is_some_and(|url| url.ends_with("/admin/pages/1/edit"))
    });
    broadcasts
        .assert_broadcasted_where::<NotificationsChanged>(|event| {
            event.channels == [format!("private-notifications.{}", publisher.id)] && event.payload["unread"] == 1
        });

    Ok(())
}

#[laravel::test]
async fn notifications_2_the_bell_shows_them_in_the_readers_language(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let mut publisher = new_publisher().await?;
    update!(publisher { locale: Some("ja".to_owned()) }).await?;

    notices::send(change("About")).await;

    app.get("/admin/notifications/summary")
        .acting_as(&publisher)
        .await
        .assert_ok()
        .assert_json_path("unread", 1)
        .assert_json_path("latest.0.text", "「About」の変更がレビューを待っています")
        .assert_json_path("latest.0.read", false);
    app.get("/admin/notifications")
        .acting_as(&publisher)
        .await
        .assert_inertia()
        .component("admin/notifications/Index")
        .equals("unread", 1)
        .equals("notifications.data.0.text", "「About」の変更がレビューを待っています");

    // Customers never open the admin.
    let customer = User::factory().create().await?;
    app.get("/admin/notifications/summary")
        .acting_as(&customer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn notifications_3_opening_one_marks_it_read_and_goes_where_it_points(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let publisher = new_publisher().await?;
    let other = new_publisher().await?;
    notices::send(change("About")).await;
    let notification = &notifications_of(&publisher).await?[0];

    app.get(format!("/admin/notifications/{}", notification.id))
        .acting_as(&publisher)
        .await
        .assert_redirect_to("/admin/pages/1/edit");
    assert!(notification.fresh().await?.unwrap().read_at.is_some());

    // Someone else's is a 404.
    let theirs = &notifications_of(&other).await?[0];
    app.get(format!("/admin/notifications/{}", theirs.id))
        .acting_as(&publisher)
        .await
        .assert_not_found();

    // A stored address elsewhere is never followed.
    let elsewhere = create!(Notification::factory() { user_id: publisher.id, url: Some("https://evil.example/x".to_owned()) })
        .await?;
    app.get(format!("/admin/notifications/{}", elsewhere.id))
        .acting_as(&publisher)
        .await
        .assert_redirect_to("/admin/notifications");

    // "Mark all as read" covers the rest.
    create!(Notification::factory() { user_id: publisher.id }).await?;
    app.post("/admin/notifications/read")
        .acting_as(&publisher)
        .await
        .assert_redirect();
    assert!(notifications_of(&publisher).await?.iter().all(|row| row.read_at.is_some()));
    assert!(notifications_of(&other).await?.iter().all(|row| row.read_at.is_none()));

    Ok(())
}

#[laravel::test]
async fn notifications_4_each_person_chooses_per_kind_and_channel(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let publisher = new_publisher().await?;

    app.put("/admin/notifications/choices")
        .acting_as(&publisher)
        .json(json!({ "choices": {
            "pages.change_proposed": { "in_app": false, "mail": false },
            "account.password_changed": { "in_app": false, "mail": false },
            "nobody.declared_this": { "in_app": true },
        } }))
        .await
        .assert_redirect();

    notices::send(change("About")).await;
    assert!(notifications_of(&publisher).await?.is_empty());
    mail.assert_not_sent::<NoticeEmail>();
    assert_eq!(mail.queued::<NoticeEmail>().len(), 0);

    // Security notices email whatever was chosen.
    app::emit!(PasswordChanged { user_id: publisher.id });
    mail.assert_queued_where::<NoticeEmail>(|queued| queued.has_to(&publisher.email));
    assert!(notifications_of(&publisher).await?.is_empty());

    // Only declared kinds and switchable channels are stored.
    let stored: Vec<(String, String)> = NotificationChoice::query()
        .filter(NotificationChoice::user_id.eq(publisher.id))
        .get()
        .await?
        .into_iter()
        .map(|choice| (choice.kind, choice.channel))
        .collect();
    assert_eq!(stored.len(), 3, "{stored:?}");
    assert!(!stored.iter().any(|(kind, channel)| kind == "nobody.declared_this"
        || (kind == "account.password_changed" && channel == "mail")));

    app.get("/admin/notifications")
        .acting_as(&publisher)
        .await
        .assert_inertia()
        .satisfies("choices", |choices: Vec<serde_json::Value>| {
            choices.iter().any(|choice| {
                choice["key"] == "pages.change_proposed" && choice["in_app"] == false && choice["mail"] == false
            }) && choices
                .iter()
                .any(|choice| choice["key"] == "account.password_changed" && choice["mail"] == true)
        });

    Ok(())
}

#[laravel::test]
async fn notifications_5_account_notices_reach_customers_by_email_only(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let customer = User::factory().create().await?;

    app::emit!(PasswordChanged { user_id: customer.id });

    mail.assert_queued_where::<NoticeEmail>(|queued| {
        queued.has_to(&customer.email) && !queued.mailable().staff && queued.mailable().text.starts_with("Your password was changed")
    });
    assert!(notifications_of(&customer).await?.is_empty());

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test]
async fn notifications_6_the_kernel_sends_notices_for_changes_and_scheduled_pages(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let publisher = new_publisher().await?;
    let author = User::factory().editor().with_two_factor().create().await?;
    let page = create!(Page::factory() { title: "Prices", author_id: Some(author.id) }).await?;

    create!(PageChange {
        page_id: page.id,
        locale: "en",
        user_id: Some(author.id),
        title: "Prices 2027",
        slug: "prices",
        body: "New prices",
    })
    .await?;
    let mine = notifications_of(&publisher).await?;
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].view("en").text, "A change to “Prices 2027” waits for review");
    assert_eq!(mine[0].url.as_deref(), Some(format!("/admin/pages/{}/edit", page.id).as_str()));

    app::emit!(PageWentLive { page: page.clone() });
    let theirs = notifications_of(&author).await?;
    assert!(theirs.iter().any(|row| row.view("en").text == "“Prices” went live as scheduled"));

    Ok(())
}

#[cfg(module = "pages")]
async fn commented_post() -> laravel::Result<Page> {
    Page::factory().published().post().create().await
}

#[cfg(module = "pages")]
fn guest_comment(page: &Page) -> serde_json::Value {
    let issued = laravel::now().timestamp().as_second() - 10;
    json!({
        "page_id": page.id,
        "name": "Ada",
        "email": "ada@example.com",
        "body": "Nice post",
        "form_token": laravel::crypt::encrypt_string(&issued.to_string()).unwrap(),
    })
}

#[cfg(module = "pages")]
#[laravel::test]
async fn notifications_7_modules_that_email_themselves_send_one_email_as_chosen(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let moderator = staff_with(&["admin.access", "comments.moderate"]).await?;
    let post = commented_post().await?;

    app.post("/comments").json(guest_comment(&post)).await.assert_redirect();

    assert_eq!(notifications_of(&moderator).await?.len(), 1);
    mail.assert_queued_times::<NewCommentEmail>(1);
    mail.assert_not_sent::<NoticeEmail>();
    assert_eq!(mail.queued::<NoticeEmail>().len(), 0);

    // Switched off, the module's own email stops too.
    create!(NotificationChoice {
        user_id: moderator.id,
        kind: "comments.new",
        channel: "mail",
        enabled: false,
    })
    .await?;
    app.post("/comments").json(guest_comment(&post)).await.assert_redirect();
    mail.assert_queued_times::<NewCommentEmail>(1);
    assert_eq!(notifications_of(&moderator).await?.len(), 2);

    Ok(())
}

fn with_reverb() -> Application {
    app::testing::configure()
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "cms"),
            ("REVERB_APP_KEY", "public-key"),
            ("REVERB_APP_SECRET", "server-secret"),
            ("REVERB_HOST", "reverb"),
            ("REVERB_PORT", "8080"),
            ("REVERB_PUBLIC_URL", "wss://ws.example.com"),
        ])
        .create()
}

#[laravel::test(app = with_reverb)]
async fn notifications_8_only_the_owner_hears_their_bell(app: Application) -> laravel::Result<()> {
    let owner = new_publisher().await?;
    let other = new_publisher().await?;
    let channel = format!("private-notifications.{}", owner.id);

    app.post("/broadcasting/auth")
        .form([("socket_id", "3.97"), ("channel_name", channel.as_str())])
        .acting_as(&owner)
        .await
        .assert_ok();
    app.post("/broadcasting/auth")
        .form([("socket_id", "3.97"), ("channel_name", channel.as_str())])
        .acting_as(&other)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn notifications_9_they_are_in_the_data_export_and_go_with_the_account(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let publisher = new_publisher().await?;
    notices::send(change("About")).await;

    let data = AccountHooks::personal_data(&MODULE, &publisher).await?.expect("there is some");
    assert_eq!(data["notifications"][0]["text"], "A change to “About” waits for review");

    AccountHooks::forget(&MODULE, &publisher).await?;
    assert!(notifications_of(&publisher).await?.is_empty());
    assert!(AccountHooks::personal_data(&MODULE, &publisher).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn notifications_10_old_read_ones_are_pruned(app: Application) -> laravel::Result<()> {
    let publisher = new_publisher().await?;
    let long_ago = laravel::now().minus(100_i64.days()).timestamp();
    let old_read = create!(Notification::factory() {
        user_id: publisher.id,
        read_at: Some(long_ago),
        created_at: long_ago,
    })
    .await?;
    let old_unread = create!(Notification::factory() { user_id: publisher.id, created_at: long_ago }).await?;
    let fresh = create!(Notification::factory() { user_id: publisher.id, read_at: Some(laravel::now().timestamp()) })
        .await?;

    app.command("notifications:prune").await.assert_exit_code(0);

    assert!(old_read.fresh().await?.is_none());
    assert!(old_unread.fresh().await?.is_some());
    assert!(fresh.fresh().await?.is_some());

    Ok(())
}

fn notifications_off() -> Application {
    with_module("notifications", false).create()
}

#[laravel::test(app = notifications_off)]
async fn notifications_11_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let publisher = new_publisher().await?;

    notices::send(change("About")).await;

    assert!(notifications_of(&publisher).await?.is_empty());
    app.get("/admin/notifications")
        .acting_as(&publisher)
        .await
        .assert_not_found();

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test]
async fn notifications_12_proposers_hear_how_their_change_was_reviewed(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let publisher = User::factory().editor().with_two_factor().create().await?;
    let author = User::factory().editor().with_two_factor().create().await?;
    let page = create!(Page::factory().published() { title: "Prices" }).await?;
    let propose = |title: &'static str| {
        create!(PageChange {
            page_id: page.id,
            locale: "",
            user_id: Some(author.id),
            title: title,
            slug: "prices",
            body: "New prices",
        })
    };

    let change = propose("Prices 2027").await?;
    app.post(format!("/admin/page-changes/{}/approval", change.id))
        .acting_as(&publisher)
        .await
        .assert_redirect();
    let change = propose("Prices 2028").await?;
    app.delete(format!("/admin/page-changes/{}", change.id))
        .acting_as(&publisher)
        .await
        .assert_redirect();

    let theirs: Vec<String> = notifications_of(&author).await?.iter().map(|row| row.view("en").text).collect();
    assert_eq!(
        theirs,
        [
            "Your change to “Prices 2027” was approved and published",
            "Your change to “Prices 2028” was turned down",
        ]
    );

    // Withdrawing your own change tells nobody.
    let change = propose("Prices 2029").await?;
    app.delete(format!("/admin/page-changes/{}", change.id))
        .acting_as(&author)
        .await
        .assert_redirect();
    assert_eq!(notifications_of(&author).await?.len(), 2);

    Ok(())
}

#[cfg(module = "pages")]
#[laravel::test]
async fn notifications_13_authors_hear_about_comments_once_they_show(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let author = User::factory().editor().with_two_factor().create().await?;
    let moderator = staff_with(&["admin.access", "comments.moderate"]).await?;
    let post = create!(Page::factory().published().post() { title: "Launch", author_id: Some(author.id) }).await?;

    app.post("/comments").json(guest_comment(&post)).await.assert_redirect();
    assert!(notifications_of(&author).await?.is_empty(), "a comment waiting for approval isn't shown yet");

    let comment = Comment::query().filter(Comment::page_id.eq(post.id)).first().await?.unwrap();
    app.put(format!("/admin/comments/{}", comment.id))
        .acting_as(&moderator)
        .json(json!({ "status": "approved" }))
        .await
        .assert_redirect();

    let theirs = notifications_of(&author).await?;
    assert_eq!(theirs.len(), 1);
    assert_eq!(theirs[0].view("en").text, "Ada commented on “Launch”");

    Ok(())
}

#[laravel::test]
async fn notifications_14_a_daily_digest_collects_the_emails(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let publisher = new_publisher().await?;

    app.put("/admin/notifications/choices")
        .acting_as(&publisher)
        .json(json!({ "digest": true }))
        .await
        .assert_redirect();

    notices::send(change("Prices")).await;
    notices::send(change("Opening hours")).await;
    notices::send(Notice::new(
        notices::PASSWORD_CHANGED,
        Audience::User(publisher.id),
        "Your password was changed.",
    ))
    .await;

    // Security notices still go straight away; the rest wait, and all still show in the admin.
    assert_eq!(mail.queued::<NoticeEmail>().len(), 1);
    assert_eq!(notifications_of(&publisher).await?.len(), 3);

    app.command("notifications:digest").await.assert_exit_code(0);
    let digests = mail.queued::<DigestEmail>();
    assert_eq!(digests.len(), 1);
    let texts: Vec<&str> = digests[0].mailable().items.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "A change to “Prices” waits for review",
            "A change to “Opening hours” waits for review"
        ]
    );
    assert_eq!(DigestItem::query().count().await?, 0);

    // Nothing new, no email.
    app.command("notifications:digest").await.assert_exit_code(0);
    assert_eq!(mail.queued::<DigestEmail>().len(), 1);

    Ok(())
}

#[laravel::test]
async fn notifications_15_chosen_notices_are_posted_to_your_chat(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let http = client::fake().with("hooks.slack.com/*", 200);
    let publisher = new_publisher().await?;
    let address = "https://hooks.slack.com/services/T000/B000/secret";

    for refused in ["http://hooks.slack.com/services/x", "https://localhost/hook", "https://10.0.0.1/hook"] {
        app.put("/admin/notifications/hook")
            .acting_as(&publisher)
            .json(json!({ "address": refused }))
            .await
            .assert_invalid(&["address"]);
    }
    app.put("/admin/notifications/hook")
        .acting_as(&publisher)
        .json(json!({ "address": address }))
        .await
        .assert_redirect();

    // Stored encrypted, and the page shows only the host.
    let stored: String = laravel::db::table("notification_hooks").value("url").await?.unwrap();
    assert_ne!(stored, address);
    app.get("/admin/notifications")
        .acting_as(&publisher)
        .await
        .assert_inertia()
        .equals("hook.host", "hooks.slack.com")
        .satisfies("hook", |hook: serde_json::Value| !hook.to_string().contains("secret"));

    // Nothing goes to chat until a kind is ticked there.
    notices::send(change("Prices")).await;
    http.assert_nothing_sent();

    app.put("/admin/notifications/choices")
        .acting_as(&publisher)
        .json(json!({ "choices": { "pages.change_proposed": { "chat": true } } }))
        .await
        .assert_redirect();
    notices::send(change("Opening hours")).await;
    http.assert_sent(|request| {
        request.url() == address
            && request.data()["text"]
                .as_str()
                .is_some_and(|text| text.starts_with("A change to “Opening hours” waits for review <http"))
    });

    // Removing the address stops it.
    app.delete("/admin/notifications/hook").acting_as(&publisher).await.assert_redirect();
    assert_eq!(laravel::db::table("notification_hooks").count().await?, 0);

    Ok(())
}

/// The assistant reads its person's notifications, never anyone else's, and marks them read.
#[laravel::test]
async fn notifications_tools_read_and_mark_your_own(_app: Application) -> laravel::Result<()> {
    let me = staff_with(&["admin.access"]).await?;
    let other = staff_with(&["admin.access"]).await?;
    let first = create!(Notification::factory() { user_id: me.id }).await?;
    create!(Notification::factory() { user_id: me.id }).await?;
    create!(Notification::factory() { user_id: other.id }).await?;
    let config = laravel::config();

    let listed = app::tools::call(&me, &config, false, "notifications_list", json!({})).await.unwrap();
    assert_eq!(listed["unread"], 2);
    assert_eq!(listed["notifications"].as_array().unwrap().len(), 2);
    assert_eq!(listed["notifications"][0]["text"], "A change to “About us” waits for review");

    let marked = app::tools::call(&me, &config, true, "notifications_mark_read", json!({ "ids": [first.id] }))
        .await
        .unwrap();
    assert_eq!(marked["marked_read"], 1);
    let unread = app::tools::call(&me, &config, false, "notifications_list", json!({ "unread_only": true }))
        .await
        .unwrap();
    assert_eq!(unread["notifications"].as_array().unwrap().len(), 1);

    app::tools::call(&me, &config, true, "notifications_mark_read", json!({})).await.unwrap();
    assert_eq!(
        Notification::query().filter(Notification::read_at.is_null()).count().await?,
        1,
        "the other person's stays unread"
    );

    Ok(())
}

/// A newer CMS release reaches staff who look after the system once, however often it's checked.
#[laravel::test]
async fn notifications_20_a_new_release_is_announced_once(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let _http = client::fake().with(
        "api.github.com/*",
        serde_json::json!({ "tag_name": "v99.0.0", "name": "99.0.0", "html_url": "https://example.com/r" }),
    );
    let keeper = staff_with(&["admin.access", "system.manage"]).await?;
    let editor = staff_with(&["admin.access", "pages.view"]).await?;

    app::support::updates::check().await?;
    app::support::updates::check().await?;

    let told = notifications_of(&keeper).await?;
    assert_eq!(told.len(), 1);
    assert_eq!(
        told[0].view("en").text,
        format!("Crustalis 99.0.0 is out. This site runs {}.", app::support::updates::current())
    );
    assert_eq!(told[0].url.as_deref(), Some("/admin/system"));
    assert!(notifications_of(&editor).await?.is_empty());

    Ok(())
}
/// An email's header links to the public site, even when the admin service sends it to a member:
/// its own `APP_URL` is the admin, which members can't use.
#[laravel::test(app = admin_service)]
async fn notifications_21_emails_link_home_to_the_public_site(_app: Application) -> laravel::Result<()> {
    let email = mail::render(NoticeEmail {
        text: "Staff hid your public profile.".to_owned(),
        url: Some("https://www.example.test/settings/public-profile".to_owned()),
        locale: "en".to_owned(),
        staff: false,
    })?;
    let html = email.html().expect("an HTML part");
    assert!(html.contains(r#"href="https://www.example.test""#), "{html}");
    assert!(!html.contains("admin.example.test"), "{html}");

    Ok(())
}

fn admin_service() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_ROLE", "admin"),
            ("APP_URL", "https://admin.example.test"),
            ("ADMIN_URL", "https://admin.example.test"),
            ("SITE_URL", "https://www.example.test"),
        ])
        .create()
}
