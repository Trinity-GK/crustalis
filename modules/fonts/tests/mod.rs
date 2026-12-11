//! Self-hosted fonts: the root views link the built font CSS, preload only the fonts in use, and
//! point the CSS variables at the fonts chosen under Admin → Settings → Fonts. Tests read
//! tests/fixtures/fonts-manifest.json.

use app::models::User;
use laravel::db::{self, values};

#[allow(dead_code)]
#[path = "../database/migrations/2026_12_24_000001_move_font_settings.rs"]
mod migration;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

fn fonts(body: &str, heading: &str) -> serde_json::Value {
    json!({ "values": { "body": body, "heading": heading } })
}

fn switched_off() -> Application {
    app::testing::configure().with_env("FONTS_ENABLED", "false").create()
}

fn behind_a_cdn() -> Application {
    app::testing::configure()
        .with_env("ASSET_URL", "https://assets.example.com")
        .create()
}

#[laravel::test]
async fn font_1_pages_load_the_chosen_fonts_from_this_site(app: Application) {
    // Defaults: Inter for text, Lora for headings.
    let html = app.get("/login").await.assert_ok().text();

    // The font CSS is inlined rather than linked, so it doesn't hold up the first paint.
    assert!(!html.contains("fonts-TEST.css"), "{html}");
    assert!(html.contains("src: url('/build/assets/inter-TEST.woff2')"), "{html}");
    assert!(html.contains(r#"href="/build/assets/inter-TEST.woff2" as="font" type="font/woff2" crossorigin"#));
    assert!(html.contains(r#"href="/build/assets/lora-TEST.woff2" as="font""#));
    assert!(html.contains("--font-body: var(--font-inter); --font-heading: var(--font-lora);"));
    // The variables are in a <style> the CSP trusts by nonce.
    assert!(html.contains(r#"<style nonce=""#));
    assert!(!html.contains("fonts.googleapis.com") && !html.contains("fonts.gstatic.com"));
}

#[laravel::test]
async fn font_2_admins_choose_the_fonts_and_only_those_are_preloaded(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.put("/admin/settings/modules/fonts")
        .acting_as(&admin)
        .json(fonts("lora", "system"))
        .await
        .assert_redirect();

    let html = app.get("/").await.assert_ok().text();
    assert!(html.contains("--font-body: var(--font-lora);"));
    assert!(!html.contains("--font-heading"), "headings follow the body font");
    assert!(html.contains(r#"href="/build/assets/lora-TEST.woff2" as="font""#));
    assert!(!html.contains(r#"href="/build/assets/inter-TEST.woff2" as="font""#));

    app.get("/admin/settings/modules/fonts")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("fields.0.options", 3)
        .equals("fields.0.options.1", json!({ "value": "inter", "label": "Inter" }))
        .equals("values.body", "lora");

    Ok(())
}

#[laravel::test]
async fn font_3_only_configured_fonts_are_accepted(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.put("/admin/settings/modules/fonts")
        .acting_as(&admin)
        .json(fonts("comic-sans", "inter"))
        .await
        .assert_invalid(&["values.body"]);
    app.put("/admin/settings/modules/fonts")
        .acting_as(&admin)
        .json(fonts("inter", "</style><script>"))
        .await
        .assert_invalid(&["values.heading"]);

    Ok(())
}

#[laravel::test(app = switched_off)]
async fn font_5_switched_off_pages_use_system_fonts(app: Application) {
    let html = app.get("/login").await.assert_ok().text();

    assert!(!html.contains("fonts-TEST.css") && !html.contains("--font-body"), "{html}");
}

#[laravel::test]
async fn font_6_a_site_keeps_the_fonts_it_chose_in_the_core_settings(app: Application) -> laravel::Result<()> {
    // What 1.3 stored, before the fonts were a module: moved by the module's migration.
    db::table("settings")
        .filter(db::col("key").like("fonts.%"))
        .delete()
        .await?;
    db::table("settings")
        .insert(values! { site_id: 1, key: "body_font", value: "lora", updated_at: 0 })
        .await?;
    migration::move_core_settings().await?;

    let html = app.get("/login").await.assert_ok().text();
    assert!(html.contains("--font-body: var(--font-lora);"));
    app.assert_database_missing("settings", json!({ "key": "body_font" }))
        .await;

    Ok(())
}

#[laravel::test(app = behind_a_cdn)]
async fn font_4_fonts_come_from_the_asset_cdn_when_there_is_one(app: Application) {
    let html = app.get("/login").await.assert_ok().text();

    // The inlined font CSS points at the CDN too.
    assert!(html.contains("src: url('https://assets.example.com/build/assets/inter-TEST.woff2')"), "{html}");
    assert!(html.contains(r#"href="https://assets.example.com/build/assets/inter-TEST.woff2""#));
}
