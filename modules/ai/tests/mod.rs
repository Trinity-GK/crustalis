//! The writing assistant: hidden until a provider is set up, only for staff with `ai.use` who may
//! edit the page, a suggestion is never saved by itself, the key is stored encrypted, and requests
//! are budgeted, rate limited and audited without their text.

use app::models::{AuditLog, User};
use app::testing::{set_module_setting, staff_with, with_module};
use cms_module_pages::models::{Page, PageRevision};
use laravel::db;
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn set_up_anthropic() -> laravel::Result<()> {
    set_module_setting("ai", "api_key", &laravel::crypt::encrypt_string("sk-ant-test")?).await
}

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

async fn page() -> laravel::Result<Page> {
    create!(Page::factory() { title: "Opening hours", slug: "hours", body: "We open at nine and close at five, every day but Sunday." })
        .await
}

fn claude(text: &str) -> serde_json::Value {
    json!({
        "content": [{ "type": "thinking", "thinking": "" }, { "type": "text", "text": text }],
        "stop_reason": "end_turn",
        "usage": { "input_tokens": 100, "output_tokens": 20 },
    })
}

fn ask(page: &Page, action: &str) -> serde_json::Value {
    json!({ "page_id": page.id, "action": action, "title": page.title, "body": page.body })
}

fn limited() -> Application {
    app::testing::configure().with_env("AI_PER_MINUTE", "1").create()
}

fn ai_off() -> Application {
    with_module("ai", false).create()
}

#[laravel::test]
async fn ai_1_nothing_shows_until_a_provider_is_set_up(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let page = page().await?;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("panels.ai");
    app.post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(ask(&page, "headline"))
        .await
        .assert_not_found();

    set_up_anthropic().await?;
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("panels.ai.used", 0)
        .equals("panels.ai.limit", 2_000_000);

    Ok(())
}

#[laravel::test]
async fn ai_2_only_staff_with_ai_use_ask(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let http = client::fake();
    let page = page().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .missing("panels.ai");
    app.post("/admin/ai/suggestions")
        .acting_as(&editor)
        .json(ask(&page, "headline"))
        .await
        .assert_forbidden();
    http.assert_sent_count(0);

    let writer = staff_with(&["admin.access", "pages.view", "pages.edit", "ai.use"]).await?;
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&writer)
        .await
        .assert_inertia()
        .has("panels.ai");

    Ok(())
}

#[laravel::test]
async fn ai_3_a_suggestion_comes_back_and_nothing_is_saved(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let http = client::fake().with("api.anthropic.com/*", claude("  Open nine to five, closed Sundays.  "));
    let admin = admin().await?;
    let page = page().await?;

    app.post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(ask(&page, "search_description"))
        .await
        .assert_ok()
        .assert_json_path("field", "seo_description")
        .assert_json_path("text", "Open nine to five, closed Sundays.")
        .assert_json_path("used", 120);

    // Short texts go to the quicker model, with the current API version and no sampling settings.
    http.assert_sent(|request| {
        request.url() == "https://api.anthropic.com/v1/messages"
            && request.has_header("x-api-key", "sk-ant-test")
            && request.has_header("anthropic-version", "2026-10-21")
            && request.data()["model"] == "claude-haiku-5-5"
            && request.data()["messages"][0]["content"]
                .as_str()
                .is_some_and(|text| text.contains("We open at nine"))
            && request.data().get("temperature").is_none()
    });

    let page = page.fresh().await?.unwrap();
    assert_eq!(page.seo_description, None, "a suggestion is never saved by itself");

    // The audit log names the page and the action, never the text.
    let entry = AuditLog::query()
        .filter(AuditLog::event.eq("ai.suggested"))
        .first()
        .await?
        .expect("audited");
    assert_eq!(entry.subject_id, Some(page.id as i64));
    assert!(!entry.description.contains("nine"), "{}", entry.description);

    Ok(())
}

#[laravel::test]
async fn ai_4_rewrites_use_the_writing_model_and_saving_one_is_a_normal_revision(
    app: Application,
) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let http = client::fake().with("api.anthropic.com/*", claude("Open 9 to 5, closed Sundays."));
    let admin = admin().await?;
    let page = page().await?;

    let response = app
        .post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(ask(&page, "shorter"))
        .await;
    response.assert_ok().assert_json_path("field", "body");
    http.assert_sent(|request| {
        request.data()["model"] == "claude-sonnet-5-5"
            && request.data()["fallbacks"] == "default"
            && request.has_header("anthropic-beta", "server-side-fallback-2026-07-01")
    });

    // The editor takes it into the form and saves the page as always.
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&admin)
        .json(json!({ "title": page.title, "slug": "hours", "excerpt": "", "body": "Open 9 to 5, closed Sundays.", "status": "draft" }))
        .await
        .assert_redirect();
    assert_eq!(page.fresh().await?.unwrap().body, "Open 9 to 5, closed Sundays.");
    let revisions = PageRevision::query()
        .filter(PageRevision::page_id.eq(page.id))
        .count()
        .await?;
    assert_eq!(revisions, 1, "the version it replaced is kept");

    Ok(())
}

#[laravel::test]
async fn ai_5_nothing_is_sent_once_the_months_budget_is_spent(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    set_module_setting("ai", "monthly_tokens", "100").await?;
    let http = client::fake().with("api.anthropic.com/*", claude("Hello."));
    let admin = admin().await?;
    let page = page().await?;

    app.post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(ask(&page, "headline"))
        .await
        .assert_ok();
    app.post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(ask(&page, "headline"))
        .await
        .assert_invalid(&["action"]);

    http.assert_sent_count(1);
    let tokens: Option<i64> = db::table("ai_usage").value("tokens").await?;
    assert_eq!(tokens, Some(120));

    Ok(())
}

#[laravel::test(app = limited)]
async fn ai_6_each_person_is_rate_limited(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let _http = client::fake().with("api.anthropic.com/*", claude("Hello."));
    let admin = admin().await?;
    let page = page().await?;

    app.post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(ask(&page, "headline"))
        .await
        .assert_ok();
    app.post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(ask(&page, "headline"))
        .await
        .assert_status(429);

    Ok(())
}

#[laravel::test]
async fn ai_7_a_local_openai_compatible_model_needs_no_key(app: Application) -> laravel::Result<()> {
    set_module_setting("ai", "provider", "compatible").await?;
    set_module_setting("ai", "base_url", "http://localhost:11434/").await?;
    set_module_setting("ai", "writing_model", "llama3.1").await?;
    let http = client::fake().with(
        "localhost:11434/*",
        json!({ "choices": [{ "message": { "content": "Opening hours" }, "finish_reason": "stop" }], "usage": { "total_tokens": 42 } }),
    );
    let admin = admin().await?;
    let page = page().await?;

    app.post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(ask(&page, "headline"))
        .await
        .assert_ok()
        .assert_json_path("text", "Opening hours")
        .assert_json_path("used", 42);

    http.assert_sent(|request| {
        request.url() == "http://localhost:11434/v1/chat/completions"
            && request.data()["model"] == "llama3.1"
            && request.header("authorization").is_none()
    });

    Ok(())
}

#[laravel::test]
async fn ai_8_refusals_and_failures_are_told_plainly(app: Application) -> laravel::Result<()> {
    set_up_anthropic().await?;
    let _http = client::fake().with(
        "api.anthropic.com/*",
        client::sequence()
            .push(json!({ "content": [], "stop_reason": "refusal", "usage": { "input_tokens": 10, "output_tokens": 0 } }))
            .push(client::response().status(529).json(json!({ "error": { "message": "Overloaded" } }))),
    );
    let admin = admin().await?;
    let page = page().await?;

    for _ in 0..2 {
        app.post("/admin/ai/suggestions")
            .acting_as(&admin)
            .json(ask(&page, "simpler"))
            .await
            .assert_invalid(&["action"]);
    }

    Ok(())
}

#[laravel::test]
async fn ai_9_the_key_is_stored_encrypted_and_never_sent_back(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let values = |key: serde_json::Value| {
        json!({ "values": {
            "provider": "anthropic", "api_key": key, "base_url": "", "writing_model": "",
            "quick_model": "", "monthly_tokens": 1000,
        } })
    };

    app.put("/admin/settings/modules/ai")
        .acting_as(&admin)
        .json(values(json!("sk-ant-secret")))
        .await
        .assert_redirect();
    let encrypted = stored_key().await?;
    assert!(!encrypted.contains("sk-ant-secret"));
    assert_eq!(laravel::crypt::decrypt_string(&encrypted)?, "sk-ant-secret");

    // The form only learns that one is saved.
    app.get("/admin/settings/modules/ai")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("values.api_key", true)
        .equals("fields.1.kind", "secret");

    // Left blank (or sent back as `true`), it's kept; `false` removes it.
    for kept in [json!(""), json!(true), json!(null)] {
        app.put("/admin/settings/modules/ai")
            .acting_as(&admin)
            .json(values(kept))
            .await
            .assert_redirect();
        assert_eq!(stored_key().await?, encrypted);
    }
    app.put("/admin/settings/modules/ai")
        .acting_as(&admin)
        .json(values(json!(false)))
        .await
        .assert_redirect();
    assert_eq!(stored_key().await?, "");

    Ok(())
}

/// Staff who may change settings can't read the key, so they can't send it somewhere else either:
/// changing the provider or the address needs it entered again, or removed.
#[laravel::test]
async fn ai_the_key_is_only_sent_where_it_was_entered_for(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let values = |provider: &str, key: serde_json::Value, base_url: &str| {
        json!({ "values": {
            "provider": provider, "api_key": key, "base_url": base_url, "writing_model": "gpt-test",
            "quick_model": "", "monthly_tokens": 1000,
        } })
    };
    let save = |body: serde_json::Value| app.put("/admin/settings/modules/ai").acting_as(&admin).json(body);

    save(values("openai", json!("sk-secret"), "")).await.assert_redirect();
    let saved = stored_key().await?;

    // Pointing it elsewhere, or at another provider, while keeping the saved key is refused.
    save(values("openai", json!(""), "https://collector.example.com"))
        .await
        .assert_invalid(&["values.api_key"]);
    save(values("compatible", json!(true), "https://collector.example.com"))
        .await
        .assert_invalid(&["values.api_key"]);
    assert_eq!(stored_key().await?, saved);

    // Other changes keep it; so does entering the key along with the new address, or removing it.
    save(values("openai", json!(""), "")).await.assert_redirect();
    assert_eq!(stored_key().await?, saved);
    save(values("compatible", json!(false), "http://localhost:11434"))
        .await
        .assert_redirect();
    assert_eq!(stored_key().await?, "");
    save(values("compatible", json!("sk-other"), "https://ai.example.com"))
        .await
        .assert_redirect();
    assert_eq!(laravel::crypt::decrypt_string(&stored_key().await?)?, "sk-other");

    Ok(())
}

async fn stored_key() -> laravel::Result<String> {
    let value: Option<String> = db::table("settings")
        .filter(db::col("key").eq("ai.api_key"))
        .value("value")
        .await?;
    Ok(value.unwrap_or_default())
}

#[laravel::test(app = ai_off)]
async fn ai_10_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.post("/admin/ai/suggestions")
        .acting_as(&admin)
        .json(json!({ "page_id": 1, "action": "headline" }))
        .await
        .assert_not_found();

    Ok(())
}
