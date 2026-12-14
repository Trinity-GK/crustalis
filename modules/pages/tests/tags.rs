//! Tags on pages: set in the editor, shown on the page, each with its own list. Their feeds are
//! tested in modules/feeds.

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::models::User;
use cms_module_pages::models::{Page, Tag};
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

#[cfg(module = "admin")]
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

#[cfg(module = "admin")]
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

    Ok(())
}
