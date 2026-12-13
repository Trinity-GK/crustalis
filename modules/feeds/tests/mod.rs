//! The site and each tag have an Atom feed, and pages point readers at them.

use app::models::User;
use cms_module_pages::models::{Page, Tag};
use app::testing::with_module;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

async fn save_with_tags(app: &Application, editor: &User, page: &Page, tags: &[&str]) {
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(editor)
        .json(json!({
            "title": page.title,
            "slug": page.slug,
            "body": page.body,
            "status": "published",
            "tags": tags,
        }))
        .await
        .assert_redirect();
}

#[laravel::test]
async fn feed_1_the_site_and_each_tag_have_an_atom_feed(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let live = Page::factory().published().create().await?;
    let draft = Page::factory().create().await?;
    save_with_tags(&app, &editor, &live, &["Rust"]).await;

    let feed = app.get("/feed.xml").await;
    feed.assert_ok()
        .assert_header("content-type", "application/atom+xml; charset=utf-8");
    let xml = feed.text();
    assert!(xml.contains("<feed xmlns=\"http://www.w3.org/2005/Atom\""));
    assert!(xml.contains(&format!("/pages/{}</id>", live.slug)));
    assert!(!xml.contains(&draft.slug), "drafts stay out of the feed");

    let tag_feed = app.get("/tags/rust/feed.xml").await;
    tag_feed.assert_ok();
    assert!(tag_feed.text().contains(&format!("/pages/{}</id>", live.slug)));

    // Pages point readers at the feed.
    app.get("/")
        .await
        .assert_ok()
        .assert_see(r#"type="application/atom+xml""#);

    Ok(())
}

#[laravel::test]
async fn feed_2_entries_carry_sanitized_html(app: Application) -> laravel::Result<()> {
    let page = Page::factory().published().create().await?;
    let mut page = page;
    laravel::model::update!(page {
        body: "**Bold** <script>alert(1)</script>"
    })
    .await?;

    let feed = app.get("/feed.xml").await;
    let xml = feed.assert_ok().text();
    assert!(xml.contains("&lt;strong&gt;Bold&lt;/strong&gt;"));
    assert!(!xml.contains("script"), "{xml}");

    Ok(())
}
#[laravel::test]
async fn feed_3_live_posts_are_in_the_feed(app: Application) -> laravel::Result<()> {
    create!(Page::factory().post().published() { slug: "launch", title: "Launch day", body: "We launched." }).await?;
    create!(Page::factory().post() { slug: "secret", title: "Secret launch", body: "Not yet." }).await?;

    let feed = app.get("/feed.xml").await.assert_ok().text();
    assert!(feed.contains("/blog/launch"));
    assert!(!feed.contains("secret"));

    Ok(())
}

#[laravel::test]
async fn feed_4_a_tag_with_no_live_pages_has_no_feed(app: Application) -> laravel::Result<()> {
    let draft = Page::factory().create().await?;
    let tag = create!(Tag { name: "Hidden", slug: "hidden" }).await?;
    draft.tags().attach(&tag).await?;

    app.get("/tags/hidden/feed.xml").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn feed_5_tag_pages_link_their_feed(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let live = Page::factory().published().create().await?;
    save_with_tags(&app, &editor, &live, &["Rust"]).await;

    app.get("/tags/rust").await.assert_inertia().equals("modules.feeds.enabled", true);

    Ok(())
}

#[laravel::test(app = feeds_off)]
async fn feed_6_the_module_can_be_switched_off(app: Application) {
    app.get("/feed.xml").await.assert_not_found();
    app.get("/")
        .await
        .assert_ok()
        .assert_dont_see(r#"type="application/atom+xml""#);
}

fn feeds_off() -> Application {
    with_module("feeds", false).create()
}
