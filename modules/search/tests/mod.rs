//! Site search: live pages only, in the visitor's language, with plain-text snippets.

use app::models::{Site, User};
use cms_module_pages::models::Page;
use app::testing::with_module;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn translate(app: &Application, page: &Page, title: &str, slug: &str, body: &str) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.put(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor)
        .form([("title", title), ("slug", slug), ("excerpt", ""), ("body", body)])
        .await
        .assert_redirect();

    Ok(())
}

#[laravel::test]
async fn search_1_finds_live_pages_by_title_and_body(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() {
        slug: "pricing",
        title: "Pricing",
        body: "Our **plans** start at ten euros. See [the FAQ](/pages/faq) for details.",
    })
    .await?;
    create!(Page::factory().published() { slug: "about", title: "About the Studio", body: "We like plans." }).await?;
    create!(Page::factory() { slug: "draft", title: "Secret plans", body: "Draft." }).await?;
    create!(Page::factory().published().trashed() { slug: "old", title: "Old plans", body: "Trashed." }).await?;

    app.get("/search?q=PLANS")
        .header("accept-language", "en")
        .await
        .assert_inertia()
        .component("Search")
        .equals("q", "PLANS")
        // Case-insensitive; never the draft or the trashed page.
        .has_count("results", 2)
        .contains(
            "results",
            json!({
                "title": "Pricing",
                "url": "/pages/pricing",
                "snippet": "Our plans start at ten euros. See the FAQ for details.",
            }),
        );

    Ok(())
}

#[laravel::test]
async fn search_2_visitors_search_in_their_language(app: Application) -> laravel::Result<()> {
    let welcome =
        create!(Page::factory().published() { slug: "welcome", title: "Welcome", body: "Hello and welcome." }).await?;
    translate(&app, &welcome, "ようこそ", "yokoso", "こんにちは、ようこそ。").await?;
    create!(Page::factory().published() { slug: "contact", title: "Contact", body: "Say hello by email." }).await?;

    // A Japanese term finds the translation...
    app.get("/search?q=こんにちは")
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .has_count("results", 1)
        .equals("results.0.title", "ようこそ")
        .equals("results.0.url", "/ja/pages/yokoso");

    // ...and an English term still finds pages, shown in Japanese when they're translated.
    app.get("/search?q=hello")
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .has_count("results", 2)
        .contains(
            "results",
            json!({ "title": "ようこそ", "url": "/ja/pages/yokoso", "snippet": "こんにちは、ようこそ。" }),
        )
        .contains(
            "results",
            json!({ "title": "Contact", "url": "/pages/contact", "snippet": "Say hello by email." }),
        );

    Ok(())
}

#[laravel::test]
async fn search_3_short_or_odd_queries_are_safe(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "a", title: "A page", body: "100% handmade." }).await?;

    app.get("/search?q=a").await.assert_inertia().has_count("results", 0);
    app.get("/search")
        .await
        .assert_inertia()
        .equals("q", "")
        .has_count("results", 0);
    // SQL wildcards are matched literally.
    app.get("/search?q=0%25").await.assert_inertia().has_count("results", 1);
    app.get("/search?q=_%25_")
        .await
        .assert_inertia()
        .has_count("results", 0);

    Ok(())
}

#[laravel::test]
async fn search_4_result_pages_stay_out_of_search_engines(app: Application) {
    app.get("/search?q=plans")
        .await
        .assert_head()
        .title(&format!("Search · {}", laravel::config().app.name))
        .has("robots");
}

#[laravel::test]
async fn search_5_finds_only_this_sites_pages(app: Application) -> laravel::Result<()> {
    let shop = create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    create!(Page::factory().published() { title: "Shop plans", slug: "shop-plans", body: "Our plans", site_id: shop.id }).await?;
    create!(Page::factory().published() { title: "Main plans", slug: "main-plans", body: "Our plans" }).await?;

    app.get("/search?q=plans")
        .header("host", "shop.test")
        .await
        .assert_inertia()
        .has_count("results", 1)
        .equals("results.0.title", "Shop plans");
    app.get("/search?q=plans")
        .await
        .assert_inertia()
        .has_count("results", 1)
        .equals("results.0.title", "Main plans");

    Ok(())
}

#[laravel::test]
async fn search_6_live_posts_are_found_at_their_address(app: Application) -> laravel::Result<()> {
    create!(Page::factory().post().published() { slug: "launch", title: "Launch day", body: "We launched." }).await?;
    create!(Page::factory().post() { slug: "secret", title: "Secret launch", body: "Not yet." }).await?;

    app.get("/search?q=launch")
        .await
        .assert_inertia()
        .has_count("results", 1)
        .equals("results.0.url", "/blog/launch");

    Ok(())
}

#[laravel::test(app = search_off)]
async fn search_7_switched_off_there_is_no_search_page(app: Application) {
    app.get("/search?q=plans").await.assert_not_found();
    app.get("/")
        .await
        .assert_inertia()
        .satisfies("modules", |modules: serde_json::Value| modules.get("search").is_none());
}

fn search_off() -> Application {
    with_module("search", false).create()
}
