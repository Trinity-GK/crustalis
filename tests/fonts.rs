//! Self-hosted fonts: the root views link the built font CSS, preload only the fonts in use, and
//! point the CSS variables at the fonts chosen in Settings. Tests read tests/fixtures/fonts-manifest.json.

use app::models::User;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

fn settings(body_font: &str, heading_font: &str) -> serde_json::Value {
    json!({ "site_name": "Acme", "body_font": body_font, "heading_font": heading_font })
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

    assert!(
        html.contains(r#"<link rel="stylesheet" href="/build/assets/fonts-TEST.css">"#),
        "{html}"
    );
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

    app.put("/admin/settings")
        .acting_as(&admin)
        .json(settings("lora", "system"))
        .await
        .assert_redirect();

    let html = app.get("/").await.assert_ok().text();
    assert!(html.contains("--font-body: var(--font-lora);"));
    assert!(!html.contains("--font-heading"), "headings follow the body font");
    assert!(html.contains("lora-TEST.woff2") && !html.contains("inter-TEST.woff2"));

    app.get("/admin/settings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("fonts", 2)
        .equals("fonts.0", json!({ "alias": "inter", "family": "Inter" }))
        .equals("settings.bodyFont", "lora");

    Ok(())
}

#[laravel::test]
async fn font_3_only_configured_fonts_are_accepted(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.put("/admin/settings")
        .acting_as(&admin)
        .json(settings("comic-sans", "inter"))
        .await
        .assert_invalid(&["body_font"]);
    app.put("/admin/settings")
        .acting_as(&admin)
        .json(settings("inter", "</style><script>"))
        .await
        .assert_invalid(&["heading_font"]);

    // Leaving the fonts out keeps the current choice.
    app.put("/admin/settings")
        .acting_as(&admin)
        .json(json!({ "site_name": "Acme" }))
        .await
        .assert_redirect();
    app.get("/admin/settings")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("settings.bodyFont", "inter")
        .equals("settings.headingFont", "lora");

    Ok(())
}

#[laravel::test(app = behind_a_cdn)]
async fn font_4_fonts_come_from_the_asset_cdn_when_there_is_one(app: Application) {
    let html = app.get("/login").await.assert_ok().text();

    assert!(html.contains(r#"href="https://assets.example.com/build/assets/fonts-TEST.css""#));
    assert!(html.contains(r#"href="https://assets.example.com/build/assets/inter-TEST.woff2""#));
}
