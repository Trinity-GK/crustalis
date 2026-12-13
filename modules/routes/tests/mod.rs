//! Addresses: languages in addresses, the slug rules and tidying mistyped addresses.

use app::models::User;
use app::testing::{set_module_setting, with_module};
use cms_module_pages::models::Page;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::Value;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

/// A live page at `/pages/welcome` with a Japanese translation at `youkoso`.
async fn welcome(app: &Application) -> laravel::Result<Page> {
    let page = create!(Page::factory().published() { slug: "welcome", title: "Welcome" }).await?;
    app.put(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor().await?)
        .form([("title", "ようこそ"), ("slug", "youkoso"), ("excerpt", ""), ("body", "こんにちは")])
        .await
        .assert_redirect();

    Ok(page)
}

fn links(alternates: &[Value]) -> Vec<(String, String)> {
    alternates
        .iter()
        .map(|a| (a["locale"].as_str().unwrap_or_default().to_owned(), a["url"].as_str().unwrap_or_default().to_owned()))
        .collect()
}

fn japanese_named_jp() -> Application {
    with_module("routes", true)
        .with_env("ROUTES_LANGUAGE_NAMES", "ja:jp")
        .create()
}

fn every_language_prefixed() -> Application {
    with_module("routes", true)
        .with_env("ROUTES_LANGUAGE_PREFIX", "all")
        .create()
}

fn interface_keeps_the_visitors_language() -> Application {
    with_module("routes", true)
        .with_env("ROUTES_ADDRESS_LANGUAGE", "false")
        .create()
}

fn routes_off() -> Application {
    with_module("routes", false)
        .with_env("ROUTES_LANGUAGE_NAMES", "ja:jp")
        .create()
}

#[laravel::test(app = japanese_named_jp)]
async fn routes_3_a_language_can_have_another_name_in_addresses(app: Application) -> laravel::Result<()> {
    welcome(&app).await?;

    app.get("/jp/pages/youkoso")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("page.title", "ようこそ")
        .satisfies("alternates", |alternates: Vec<Value>| {
            links(&alternates)
                == [
                    ("en".to_owned(), "/pages/welcome".to_owned()),
                    ("ja".to_owned(), "/jp/pages/youkoso".to_owned()),
                ]
        });

    // The code still works, as a permanent redirect to the name, so old links keep working.
    app.get("/ja/pages/youkoso")
        .await
        .assert_status(301)
        .assert_redirect_to("/jp/pages/youkoso");
    // So do posts' and other types' addresses.
    app.get("/ja/blog/anything").await.assert_redirect_to("/jp/blog/anything");
    app.get("/fr/pages/youkoso").await.assert_not_found();

    #[cfg(module = "seo")]
    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_see("/jp/pages/youkoso")
        .assert_dont_see("/ja/pages/youkoso");

    Ok(())
}

#[laravel::test(app = every_language_prefixed)]
async fn routes_4_every_language_can_have_a_prefix(app: Application) -> laravel::Result<()> {
    welcome(&app).await?;

    app.get("/en/pages/welcome")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("page.title", "Welcome")
        .satisfies("alternates", |alternates: Vec<Value>| {
            links(&alternates)
                == [
                    ("en".to_owned(), "/en/pages/welcome".to_owned()),
                    ("ja".to_owned(), "/ja/pages/youkoso".to_owned()),
                ]
        });

    app.get("/pages/welcome")
        .await
        .assert_status(301)
        .assert_redirect_to("/en/pages/welcome");
    app.get("/ja/pages/youkoso").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn routes_5_a_page_shows_the_interface_in_its_addresses_language(app: Application) -> laravel::Result<()> {
    welcome(&app).await?;

    app.get("/ja/pages/youkoso")
        .header("accept-language", "en")
        .await
        .assert_inertia()
        .equals("locale", "ja");
    // An address without a language keeps the visitor's.
    app.get("/pages/welcome")
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .equals("locale", "ja");

    Ok(())
}

#[laravel::test(app = interface_keeps_the_visitors_language)]
async fn routes_6_the_interface_can_keep_the_visitors_language(app: Application) -> laravel::Result<()> {
    welcome(&app).await?;

    app.get("/ja/pages/youkoso")
        .header("accept-language", "en")
        .await
        .assert_inertia()
        .equals("locale", "en");

    Ok(())
}

#[laravel::test(app = routes_off)]
async fn routes_7_switched_off_addresses_work_as_without_the_module(app: Application) -> laravel::Result<()> {
    welcome(&app).await?;

    app.get("/ja/pages/youkoso").await.assert_ok();
    app.get("/jp/pages/youkoso").await.assert_not_found();
    app.get("/PAGES/WELCOME").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn routes_8_the_editor_suggests_slugs_by_the_sites_rules(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    set_module_setting("routes", "slug_max_length", "20").await?;
    set_module_setting("routes", "slug_skip_words", "a, the, of").await?;
    set_module_setting("routes", "slug_fallback", "date").await?;

    app.get("/admin/slug-suggestions?title=The%20Story%20of%20a%20Cr%C3%A8me%20Br%C3%BBl%C3%A9e%20Recipe&content_type=post")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_path("slug", "story-creme-brulee")
        .assert_json_path("fallback", false);

    let today = laravel::now().strftime("%Y-%m-%d").to_string();
    app.get("/admin/slug-suggestions?title=%E4%BC%9A%E7%A4%BE%E6%A6%82%E8%A6%81")
        .acting_as(&editor)
        .await
        .assert_json_path("slug", today.as_str())
        .assert_json_path("fallback", true);

    Ok(())
}

#[laravel::test]
async fn routes_9_mistyped_addresses_are_tidied_when_nothing_answers(app: Application) -> laravel::Result<()> {
    welcome(&app).await?;

    app.get("/PAGES/Welcome").await.assert_status(301).assert_redirect_to("/pages/welcome");
    app.get("/Pages/Welcome/?ref=news").await.assert_redirect_to("/pages/welcome?ref=news");
    app.get("/pages//welcome").await.assert_redirect();
    // Not content: capitals stay, and an address that answers is left alone. Nor does a
    // percent-encoded address change case.
    app.get("/Search").await.assert_not_found();
    app.get("/Pages/Caf%C3%A9").await.assert_not_found();
    app.get("/pages/welcome").await.assert_ok();
    app.get("/JA/Pages/Youkoso").await.assert_redirect_to("/ja/pages/youkoso");
    // Nothing to find at the tidy address: still a 404, not a redirect to another one.
    app.get("/Pages/Missing").await.assert_not_found();
    app.get("/old-page/").await.assert_not_found();

    set_module_setting("routes", "tidy", "0").await?;
    app.get("/PAGES/Welcome").await.assert_not_found();

    Ok(())
}

#[laravel::test(app = misconfigured)]
async fn routes_10_mistakes_in_the_language_settings_are_reported_and_ignored(app: Application) -> laravel::Result<()> {
    welcome(&app).await?;

    app.command("doctor")
        .await
        .assert_failed()
        .assert_output_contains("ROUTES_LANGUAGE_PREFIX=everything")
        .assert_output_contains("`blog` is already the start of other addresses");

    // The bad name is left out and the bad prefix setting reads as the default.
    app.get("/ja/pages/youkoso").await.assert_ok();
    app.get("/pages/welcome").await.assert_ok();

    Ok(())
}

fn misconfigured() -> Application {
    with_module("routes", true)
        .with_envs([("ROUTES_LANGUAGE_PREFIX", "everything"), ("ROUTES_LANGUAGE_NAMES", "ja:blog")])
        .create()
}

fn every_language_named() -> Application {
    with_module("routes", true)
        .with_envs([("ROUTES_LANGUAGE_PREFIX", "all"), ("ROUTES_LANGUAGE_NAMES", "en:english,ja:nihongo")])
        .create()
}

#[laravel::test(app = every_language_named)]
async fn routes_12_the_default_language_can_have_a_name_too(app: Application) -> laravel::Result<()> {
    welcome(&app).await?;

    app.get("/english/pages/welcome")
        .await
        .assert_ok()
        .assert_inertia()
        .satisfies("alternates", |alternates: Vec<Value>| {
            links(&alternates)
                == [
                    ("en".to_owned(), "/english/pages/welcome".to_owned()),
                    ("ja".to_owned(), "/nihongo/pages/youkoso".to_owned()),
                ]
        });
    for old in ["/en/pages/welcome", "/pages/welcome"] {
        app.get(old)
            .await
            .assert_status(301)
            .assert_redirect_to("/english/pages/welcome");
    }
    app.get("/ja/pages/youkoso").await.assert_redirect_to("/nihongo/pages/youkoso");

    // A content type staff define can't take a language's name as its address.
    app.post("/admin/content-model")
        .acting_as(&User::factory().admin().with_two_factor().create().await?)
        .json(serde_json::json!({
            "key": "notes",
            "singular": "Note",
            "plural": "Notes",
            "prefix": "nihongo",
            "icon": "i-lucide-circle-help",
            "fields": [],
        }))
        .await
        .assert_invalid(&["prefix"]);

    Ok(())
}
