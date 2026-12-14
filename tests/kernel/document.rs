//! The HTML document around every page: its language and the theme script.

use laravel::testing::prelude::*;

#[laravel::test]
async fn i18n_9_the_document_language_follows_the_page(app: Application) {
    let japanese = app.get("/login").header("accept-language", "ja").await.text();
    assert!(japanese.contains(r#"<html lang="ja">"#));

    let english = app.get("/login").header("accept-language", "en").await.text();
    assert!(english.contains(r#"<html lang="en">"#));
}

#[laravel::test]
async fn svc_7_the_theme_is_applied_before_paint_within_the_csp(app: Application) {
    let page = app.get("/login").await;
    let html = page.text();

    assert!(html.contains("localStorage.getItem('theme')"));
    assert!(html.contains(r#"<meta name="color-scheme" content="light dark">"#));

    // The inline script carries the same nonce as the response's CSP (when the CSP is on).
    if let Some(csp) = page
        .headers()
        .get("content-security-policy")
        .and_then(|value| value.to_str().ok())
    {
        let nonce = csp
            .split("'nonce-")
            .nth(1)
            .and_then(|rest| rest.split('\'').next())
            .unwrap();
        assert!(html.contains(&format!(r#"<script nonce="{nonce}">"#)));
    }
}
