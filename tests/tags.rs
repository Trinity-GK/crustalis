//! Tags on pages: set in the editor, shown on the page, each with its own list and feed.

use app::models::{Page, Tag, User};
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
async fn tag_2_editors_tag_pages_and_names_are_tidied(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = Page::factory().published().create().await?;

    save_with_tags(&app, &editor, &page, &["Release notes", " release   NOTES ", "Rust"]).await;

    let names: Vec<String> = page.tags().get().await?.into_iter().map(|tag| tag.name).collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"Release notes".to_owned()) && names.contains(&"Rust".to_owned()));

    // Saving again with fewer tags removes the others from the page.
    save_with_tags(&app, &editor, &page, &["rust"]).await;
    let names: Vec<String> = page.tags().get().await?.into_iter().map(|tag| tag.name).collect();
    assert_eq!(names, ["Rust"]);
    assert_eq!(
        Tag::query().count().await?,
        2,
        "existing tags are reused, not duplicated"
    );

    Ok(())
}

#[laravel::test]
async fn tag_3_pages_show_their_tags_and_tag_pages_list_live_pages(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let live = Page::factory().published().create().await?;
    let draft = Page::factory().create().await?;
    save_with_tags(&app, &editor, &live, &["Rust"]).await;
    draft
        .tags()
        .sync([Tag::first_where(Tag::slug.eq("rust")).await?.unwrap().id])
        .await?;

    app.get(format!("/pages/{}", live.slug))
        .await
        .assert_inertia()
        .equals("tags.0.name", "Rust")
        .equals("tags.0.url", "/tags/rust");

    app.get("/tags/rust")
        .await
        .assert_inertia()
        .component("tags/Show")
        .equals("tag.name", "Rust")
        .has_count("pages", 1)
        .equals("pages.0.id", live.id);

    app.get("/tags/nothing-here").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn tag_4_a_tag_with_no_live_pages_has_no_page(app: Application) -> laravel::Result<()> {
    let draft = Page::factory().create().await?;
    let tag = laravel::model::create!(Tag {
        name: "Hidden",
        slug: "hidden"
    })
    .await?;
    draft.tags().attach(&tag).await?;

    app.get("/tags/hidden").await.assert_not_found();
    app.get("/tags/hidden/feed.xml").await.assert_not_found();

    Ok(())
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
