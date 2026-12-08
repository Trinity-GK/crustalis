use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn requests_with_bad_tokens_are_throttled_too(app: Application) {
    for _ in 0..120 {
        app.get("/api/me")
            .header("authorization", "Bearer cms_not-a-real-token")
            .await
            .assert_unauthorized();
    }

    app.get("/api/me")
        .header("authorization", "Bearer cms_not-a-real-token")
        .await
        .assert_too_many_requests();
}
