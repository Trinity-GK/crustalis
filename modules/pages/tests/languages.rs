// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

#[cfg(module = "accounts")]
use cms_module_accounts::mail::ResetPasswordEmail;
use app::models::User;
use cms_module_pages::models::{Page, PageTranslation};
use app::support::honeypot;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";
const JAPANESE: &str = "ja-JP,ja;q=0.9";

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

// --- Server messages ------------------------------------------------------------------------------

#[laravel::test]
async fn i18n_3_validation_errors_reach_the_page_translated(app: Application) {
    let failed = app
        .post("/login")
        .header("accept-language", JAPANESE)
        .form([("email", ""), ("password", "")])
        .await;
    failed.assert_redirect();

    app.get("/login")
        .header("accept-language", JAPANESE)
        .with_cookies_from(&failed)
        .await
        .assert_inertia()
        .equals("errors.email", "メールアドレスを入力してください。")
        .equals("errors.password", "パスワードを入力してください。");

    let unknown = app
        .put("/locale")
        .header("accept-language", JAPANESE)
        .form([("locale", "xx")])
        .await;

    app.get("/login")
        .header("accept-language", JAPANESE)
        .with_cookies_from(&unknown)
        .await
        .assert_inertia()
        .equals("errors.locale", "その言語は利用できません。");
}

#[cfg(module = "admin")]
#[laravel::test]
async fn i18n_3_live_validation_is_translated_too(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .header("accept-language", JAPANESE)
        .header("precognition", "true")
        .header("precognition-validate-only", "title,slug")
        .json(json!({ "title": "", "slug": "Not A Slug!", "body": "", "status": "draft" }))
        .await
        .assert_unprocessable()
        .assert_json_path("errors.title.0", "タイトルを入力してください。")
        .assert_json_path(
            "errors.slug.0",
            "スラッグには半角英小文字、数字、単一のハイフンのみ使えます。",
        );

    Ok(())
}

#[cfg(module = "accounts")]
#[laravel::test]
async fn i18n_5_a_signed_in_users_language_is_remembered(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;
    login.assert_redirect();

    app.put("/locale")
        .with_cookies_from(&login)
        .form([("locale", "ja")])
        .await
        .assert_redirect();

    let user = User::find(user.id).await?.unwrap();
    assert_eq!(user.locale.as_deref(), Some("ja"));

    // A fresh sign-in on another browser that prefers English still gets Japanese...
    let elsewhere = app
        .post("/login")
        .header("accept-language", "en-US")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    let saved = app
        .put("/settings/profile")
        .header("accept-language", "en-US")
        .with_cookies_from(&elsewhere)
        .form([
            ("name", user.name.as_str()),
            ("email", user.email.as_str()),
            ("current_password", PASSWORD),
        ])
        .await;
    saved.assert_redirect();

    app.get("/settings/profile")
        .header("accept-language", "en-US")
        .with_cookies_from(&saved)
        .await
        .assert_inertia()
        .equals("locale", "ja")
        .equals("status", "プロフィールを更新しました。");

    Ok(())
}

#[cfg(module = "accounts")]
#[laravel::test]
async fn i18n_6_reset_emails_use_the_users_language(app: Application) -> laravel::Result<()> {
    let mail = laravel::mail::fake();
    let japanese = create!(User::factory() { locale: Some("ja".to_owned()) }).await?;
    let english = User::factory().create().await?;

    for user in [&japanese, &english] {
        let token = honeypot::issue()?.token;
        app.travel(3.seconds());
        app.post("/forgot-password")
            .form([("email", user.email.as_str()), ("form_token", token.as_str())])
            .await
            .assert_redirect();
    }

    mail.assert_queued_where::<ResetPasswordEmail>(|email| {
        email.has_to(&japanese.email)
            && email.subject() == "パスワードの再設定"
            && email.html().is_some_and(|html| html.contains("パスワードを再設定"))
            && email.mailable().url.contains("/reset-password/")
    });
    mail.assert_queued_where::<ResetPasswordEmail>(|email| {
        email.has_to(&english.email) && email.subject() == "Reset your password"
    });

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn i18n_7_each_service_gets_its_own_interface_strings(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.get("/login")
        .header("accept-language", JAPANESE)
        .await
        .assert_inertia()
        .equals("messages.Log in", "ログイン");

    app.get("/admin/pages")
        .acting_as(&editor)
        .header("accept-language", JAPANESE)
        .await
        .assert_inertia()
        .satisfies("messages", |messages: serde_json::Map<String, serde_json::Value>| {
            messages.get("Save translation").and_then(|value| value.as_str()) == Some("翻訳を保存")
        });

    Ok(())
}

// --- Translated pages -----------------------------------------------------------------------------

async fn translate(app: &Application, editor: &User, page: &Page, slug: &str) {
    app.put(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(editor)
        .form([
            ("title", "ようこそ"),
            ("slug", slug),
            ("excerpt", "はじめに"),
            ("body", "**こんにちは**"),
        ])
        .await
        .assert_redirect();
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_10_pages_can_be_read_in_each_language(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page::factory().published() { slug: "welcome", title: "Welcome" }).await?;

    translate(&app, &editor, &page, "youkoso").await;

    app.get("/ja/pages/youkoso")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("page.title", "ようこそ")
        .equals("page.locale", "ja")
        .satisfies("bodyHtml", |html: String| html.contains("<strong>こんにちは</strong>"))
        .satisfies("alternates", |alternates: Vec<serde_json::Value>| {
            alternates
                .iter()
                .any(|a| a["locale"] == "en" && a["url"] == "/pages/welcome")
                && alternates
                    .iter()
                    .any(|a| a["locale"] == "ja" && a["url"] == "/ja/pages/youkoso")
        });

    app.get("/pages/welcome")
        .await
        .assert_inertia()
        .equals("page.title", "Welcome");

    app.get("/")
        .header("accept-language", JAPANESE)
        .await
        .assert_inertia()
        .equals("pages.0.title", "ようこそ")
        .equals("pages.0.url", "/ja/pages/youkoso");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_10_translations_follow_the_pages_status(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let draft = Page::factory().create().await?;
    let trashed = Page::factory().published().trashed().create().await?;

    translate(&app, &editor, &draft, "shitagaki").await;
    create!(PageTranslation {
        page_id: trashed.id,
        locale: "ja",
        title: "削除済み",
        slug: "sakujo",
        body: "…",
    })
    .await?;

    app.get("/ja/pages/shitagaki").await.assert_not_found();
    app.get("/ja/pages/shitagaki").acting_as(&editor).await.assert_ok();
    app.get("/ja/pages/sakujo").await.assert_not_found();
    app.get("/ja/pages/missing").await.assert_not_found();

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_11_translation_slugs_are_unique_per_language(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let first = Page::factory().published().create().await?;
    let second = Page::factory().published().create().await?;

    translate(&app, &editor, &first, "about").await;

    app.put(format!("/admin/pages/{}/translations/ja", second.id))
        .acting_as(&editor)
        .form([("title", "x"), ("slug", "about"), ("body", "x")])
        .await
        .assert_invalid(&["slug"]);

    // The default language is the page itself, and unknown languages don't exist.
    for locale in ["en", "xx"] {
        app.put(format!("/admin/pages/{}/translations/{locale}", second.id))
            .acting_as(&editor)
            .form([("title", "x"), ("slug", "x"), ("body", "x")])
            .await
            .assert_not_found();
    }

    let user = User::factory().create().await?;
    app.put(format!("/admin/pages/{}/translations/ja", second.id))
        .acting_as(&user)
        .form([("title", "x"), ("slug", "x"), ("body", "x")])
        .await
        .assert_forbidden();

    app.delete(format!("/admin/pages/{}/translations/ja", first.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(
        PageTranslation::first_where(PageTranslation::page_id.eq(first.id))
            .await?
            .is_none()
    );

    Ok(())
}

#[laravel::test]
async fn page_19_the_default_languages_code_leads_to_its_address_without_it(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() { slug: "welcome", title: "Welcome" }).await?;
    create!(Page::factory().published() { slug: "launch", title: "Launch", content_type: "post" }).await?;

    app.get("/en/pages/welcome")
        .await
        .assert_status(301)
        .assert_redirect_to("/pages/welcome");
    app.get("/en/blog/launch").await.assert_redirect_to("/blog/launch");
    // A first part that names no language finds nothing.
    app.get("/xx/pages/welcome").await.assert_not_found();

    Ok(())
}
