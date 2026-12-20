//! Browser notifications: staff turn them on per browser and get their notices there, visitors ask
//! for new posts (all or by tag), each push is encrypted for its browser and signed, and a browser
//! its push service has dropped is removed.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use cms_module_pages::models::{Page, PageStatus, Tag};
use cms_module_web_push::MODULE;
use cms_module_web_push::models::{Announcement, NOTICES, POSTS, Subscription};
use cms_module_web_push::push::{Keys, Message};
use app::models::User;
use app::modules::{AccountHooks, Module};
use app::notices::{self, Audience, Notice};
use app::testing::{set_module_setting, staff_with};
use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use web_push_native::p256::SecretKey;
use web_push_native::p256::elliptic_curve::Generate;
use web_push_native::p256::elliptic_curve::sec1::ToSec1Point;

fn with_keys() -> Application {
    let (public, private) = Keys::generate();
    app::testing::configure()
        .with_env("WEB_PUSH_PUBLIC_KEY", &public)
        .with_env("WEB_PUSH_PRIVATE_KEY", &private)
        .with_env("WEB_PUSH_CONTACT", "mailto:owner@example.test")
        .create()
}

/// A browser's side of a subscription: its keys, and the endpoint its push service gave it.
struct Browser {
    secret: SecretKey,
    auth: [u8; 16],
    endpoint: String,
}

impl Browser {
    fn new(name: &str) -> Self {
        Self {
            secret: SecretKey::generate(),
            auth: [7; 16],
            endpoint: format!("https://push.example.test/{name}"),
        }
    }

    fn subscription(&self) -> serde_json::Value {
        json!({
            "endpoint": self.endpoint,
            "p256dh": URL_SAFE_NO_PAD.encode(self.secret.public_key().to_sec1_point(false).as_bytes()),
            "auth": URL_SAFE_NO_PAD.encode(self.auth),
        })
    }

    /// What the browser shows for the push sent to it, decrypted with its own keys.
    fn read(&self, body: &[u8]) -> Message {
        let plain = web_push_native::decrypt(body.to_vec(), &self.secret, &self.auth).expect("a push it can read");
        serde_json::from_slice(&plain).expect("a message")
    }
}

fn change(title: &str) -> Notice {
    Notice::new(
        notices::CHANGE_PROPOSED,
        Audience::Permission(cms_module_pages::permissions::PAGES_PUBLISH),
        "A change to “:title” waits for review",
    )
    .with("title", title)
    .link("/admin/pages/1/edit")
}

async fn publisher() -> laravel::Result<User> {
    staff_with(&["admin.access", "pages.view", "pages.publish"]).await
}

/// A post with `tags` put live by hand, as the editor does: saved, tagged, then published.
async fn publish_post(tags: &[&Tag]) -> laravel::Result<Page> {
    let mut post = Page::factory().post().create().await?;
    for tag in tags {
        post.tags().attach(*tag).await?;
    }
    update!(post {
        status: PageStatus::Published,
        published_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(post)
}

#[laravel::test(app = with_keys)]
async fn web_push_1_staff_get_their_notices_in_the_browsers_they_switched_on(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let editor = publisher().await?;
    let other = publisher().await?;
    let browser = Browser::new("editor");

    app.post("/admin/web-push/subscription")
        .acting_as(&editor)
        .json(browser.subscription())
        .await
        .assert_redirect();
    assert_eq!(Subscription::query().filter(Subscription::audience.eq(NOTICES)).count().await?, 1);

    notices::send(change("About")).await;

    // Only the browser that was switched on; the other publisher has none.
    http.assert_sent_count(1);
    let (request, _) = http.recorded().remove(0);
    assert_eq!(request.url(), browser.endpoint);
    assert!(request.has_header("content-encoding", "aes128gcm"));
    assert!(request.header("authorization").is_some_and(|value| value.starts_with("vapid t=")));
    let message = browser.read(request.body());
    assert_eq!(message.body, "A change to “About” waits for review");
    assert!(message.url.is_some_and(|url| url.ends_with("/admin/pages/1/edit")));
    assert!(other.id != editor.id);

    Ok(())
}

#[laravel::test(app = with_keys)]
async fn web_push_2_the_browser_follows_the_bell_until_chosen_apart(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let editor = publisher().await?;
    app.post("/admin/web-push/subscription")
        .acting_as(&editor)
        .json(Browser::new("editor").subscription())
        .await
        .assert_redirect();

    // The bell's choice carries over while Browser has none of its own.
    assert!(notices::wants(&editor, notices::CHANGE_PROPOSED, notices::Channel::Push).await?);
    app.put("/admin/notifications/choices")
        .acting_as(&editor)
        .json(json!({ "choices": { "pages.change_proposed": { "push": false } } }))
        .await
        .assert_redirect();
    app.get("/admin/notifications")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies("choices", |choices: Vec<serde_json::Value>| {
            choices.iter().any(|choice| {
                choice["key"] == "pages.change_proposed" && choice["push"] == false && choice["in_app"] == true
            })
        });

    notices::send(change("About")).await;
    http.assert_sent_count(0);

    // Switched off in this browser: nothing more goes to it.
    app.delete("/admin/web-push/subscription")
        .acting_as(&editor)
        .json(json!({ "endpoint": "https://push.example.test/editor" }))
        .await
        .assert_redirect();
    assert_eq!(Subscription::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = with_keys)]
async fn web_push_3_visitors_get_new_posts_with_the_tags_they_chose(app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let rust = create!(Tag { name: "Rust", slug: "rust" }).await?;
    let vue = create!(Tag { name: "Vue", slug: "vue" }).await?;
    let everything = Browser::new("everything");
    let rust_only = Browser::new("rust");
    let vue_only = Browser::new("vue");

    app.post("/web-push/subscriptions").json(everything.subscription()).await.assert_redirect();
    let mut chosen = rust_only.subscription();
    chosen["tags"] = json!([rust.id]);
    app.post("/web-push/subscriptions").json(chosen).await.assert_redirect();
    let mut chosen = vue_only.subscription();
    chosen["tags"] = json!([vue.id]);
    app.post("/web-push/subscriptions").json(chosen).await.assert_redirect();
    assert_eq!(Subscription::query().filter(Subscription::audience.eq(POSTS)).count().await?, 3);

    let mut post = publish_post(&[&rust]).await?;

    http.assert_sent_count(2);
    http.assert_sent(|request| request.url() == everything.endpoint);
    http.assert_sent(|request| request.url() == rust_only.endpoint);
    let (request, _) = http
        .recorded()
        .into_iter()
        .find(|(request, _)| request.url() == rust_only.endpoint)
        .expect("a push to the Rust browser");
    let message = rust_only.read(request.body());
    assert_eq!(message.title, post.title);
    assert!(message.url.is_some_and(|url| url.ends_with(&format!("/{}", post.slug))));

    // Publishing it again, or editing it, doesn't push it twice.
    update!(post { status: PageStatus::Draft }).await?;
    update!(post { status: PageStatus::Published }).await?;
    http.assert_sent_count(2);
    assert_eq!(Announcement::query().count().await?, 1);

    // Pages aren't posts: nothing goes out for them.
    let mut page = Page::factory().create().await?;
    update!(page { status: PageStatus::Published, published_at: Some(laravel::now().timestamp()) }).await?;
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test(app = with_keys)]
async fn web_push_4_a_browser_its_push_service_dropped_is_removed(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("push.example.test/gone", 410)
        .with("push.example.test/busy", 503)
        .with("*", 201);
    for name in ["gone", "busy", "fine"] {
        app.post("/web-push/subscriptions")
            .json(Browser::new(name).subscription())
            .await
            .assert_redirect();
    }

    publish_post(&[]).await?;

    http.assert_sent_count(3);
    let left: Vec<String> = Subscription::query().pluck(Subscription::endpoint).await?;
    assert_eq!(left.len(), 2);
    assert!(!left.iter().any(|endpoint| endpoint.ends_with("/gone")));
    // A push service that's only busy keeps the browser; the one that took it records when.
    let fine = Subscription::query()
        .filter(Subscription::endpoint.eq("https://push.example.test/fine"))
        .first()
        .await?
        .expect("kept");
    assert!(fine.last_sent_at.is_some());

    Ok(())
}

#[laravel::test(app = with_keys)]
async fn web_push_5_only_real_push_services_are_kept(app: Application) -> laravel::Result<()> {
    let browser = Browser::new("one");

    let mut plain = browser.subscription();
    plain["endpoint"] = json!("http://push.example.test/one");
    app.post("/web-push/subscriptions").json(plain).await.assert_unprocessable();
    // Nor an address on the site's own network, which it would otherwise post to on every new post.
    for inside in ["https://169.254.169.254/latest/meta-data", "https://10.0.0.5/hook", "https://localhost/push", "https://intranet/push"] {
        let mut private = browser.subscription();
        private["endpoint"] = json!(inside);
        app.post("/web-push/subscriptions").json(private).await.assert_unprocessable();
    }
    let mut broken = browser.subscription();
    broken["p256dh"] = json!("not-a-key");
    app.post("/web-push/subscriptions").json(broken).await.assert_unprocessable();
    assert_eq!(Subscription::query().count().await?, 0);

    // The same browser twice is one subscription, with its latest choice.
    app.post("/web-push/subscriptions").json(browser.subscription()).await.assert_redirect();
    app.post("/web-push/subscriptions").json(browser.subscription()).await.assert_redirect();
    assert_eq!(Subscription::query().count().await?, 1);

    app.delete("/web-push/subscriptions")
        .json(json!({ "endpoint": browser.endpoint }))
        .await
        .assert_redirect();
    assert_eq!(Subscription::query().count().await?, 0);

    // Staff switch new posts off for visitors: the button goes, and asking is refused.
    set_module_setting("web_push", "posts", "0").await?;
    app.post("/web-push/subscriptions").json(browser.subscription()).await.assert_not_found();
    app.get("/").await.assert_inertia().equals("modules.web_push.posts", false);

    Ok(())
}

#[laravel::test]
async fn web_push_6_without_keys_nothing_is_offered(app: Application) -> laravel::Result<()> {
    let editor = publisher().await?;

    app.post("/web-push/subscriptions")
        .json(Browser::new("one").subscription())
        .await
        .assert_not_found();
    app.post("/admin/web-push/subscription")
        .acting_as(&editor)
        .json(Browser::new("two").subscription())
        .await
        .assert_not_found();
    app.get("/").await.assert_inertia().missing("modules.web_push");
    assert!(
        MODULE
            .checks(&laravel::config())
            .iter()
            .any(|check| check.message.contains("web-push:keys"))
    );

    Ok(())
}

#[laravel::test(app = with_keys)]
async fn web_push_7_browsers_are_in_the_data_export_and_go_with_the_account(app: Application) -> laravel::Result<()> {
    let editor = publisher().await?;
    app.post("/admin/web-push/subscription")
        .acting_as(&editor)
        .json(Browser::new("editor").subscription())
        .await
        .assert_redirect();

    let data = AccountHooks::personal_data(&MODULE, &editor).await?.expect("their browsers");
    assert_eq!(data["browsers"][0]["push_service"], "push.example.test");
    // The endpoint works like a password, so it isn't in the file.
    assert!(!data.to_string().contains("/editor"));

    AccountHooks::forget(&MODULE, &editor).await?;
    assert_eq!(Subscription::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = with_keys)]
async fn web_push_8_the_worker_and_keys_command(app: Application) -> laravel::Result<()> {
    app.get("/web-push/worker.js")
        .await
        .assert_ok()
        .assert_header("content-type", "text/javascript; charset=utf-8")
        .assert_see("showNotification");
    app.command("web-push:keys")
        .await
        .assert_successful()
        .assert_output_contains("WEB_PUSH_PUBLIC_KEY=")
        .assert_output_contains("WEB_PUSH_PRIVATE_KEY=");

    Ok(())
}
