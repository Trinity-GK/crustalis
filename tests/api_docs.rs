//! The OpenAPI description matches what the API really returns.

use std::collections::BTreeSet;

use app::models::{Page, User};
use laravel::model::create;
use laravel::testing::prelude::*;

fn sudo() -> serde_json::Value {
    json!({ "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } })
}

async fn token(app: &Application, user: &User) -> String {
    app.post("/settings/api-tokens")
        .acting_as(user)
        .with_session(sudo())
        .form([
            ("name", "Docs"),
            ("abilities[]", "profile:read"),
            ("abilities[]", "pages:read"),
        ])
        .await
        .session("api_token_created")
        .and_then(|token| token.as_str().map(str::to_owned))
        .expect("a token was created")
}

fn keys(value: &serde_json::Value) -> BTreeSet<String> {
    value.as_object().expect("an object").keys().cloned().collect()
}

fn documented(spec: &serde_json::Value, schema: &str) -> BTreeSet<String> {
    keys(&spec["components"]["schemas"][schema]["properties"])
}

#[laravel::test]
async fn api_docs_describe_every_field_the_api_returns(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(Page::factory().published() { slug: "hello", excerpt: "Hi" }).await?;
    let token = token(&app, &user).await;

    let spec = app.get("/api/openapi.json").await.assert_ok().json();
    assert_eq!(spec["openapi"], "3.1.0");

    let me = app
        .get("/api/me")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .json();
    assert_eq!(
        keys(&me),
        documented(&spec, "ApiUser"),
        "ApiUser in the spec vs /api/me"
    );

    let pages = app
        .get("/api/pages")
        .header("authorization", format!("Bearer {token}"))
        .await
        .assert_ok()
        .json();
    assert_eq!(
        keys(&pages[0]),
        documented(&spec, "ApiPage"),
        "ApiPage in the spec vs /api/pages"
    );

    // Every documented path exists.
    for path in keys(&spec["paths"]) {
        let status = app
            .get(format!("/api{path}"))
            .header("authorization", format!("Bearer {token}"))
            .await
            .status();
        assert!(status.is_success(), "/api{path} answered {status}");
    }

    Ok(())
}

#[laravel::test]
async fn api_docs_have_a_readable_page(app: Application) {
    app.get("/api/docs")
        .await
        .assert_inertia()
        .component("ApiDocs")
        .equals("spec.paths./me.get.x-ability", "profile:read");
}
