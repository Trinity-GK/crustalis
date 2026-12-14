//! Uploads over the API (`src/media.rs`): the media library's own checks, safe retries, and the
//! scope, the site's settings and the owner's role all needed.

use app::models::AuditLog;
use cms_module_media::models::Media;
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;

use super::content::{admin, allow_writing, bearer, token, writer};

/// API-18: an upload goes through the library's checks, lands in it with its addresses, is in the
/// audit log under the token's name, and a retry with the same key doesn't add it twice.
#[laravel::test]
async fn api_18_files_are_uploaded_with_the_librarys_checks(app: Application) -> laravel::Result<()> {
    allow_writing(&["media"], &[]).await?;
    let admin = admin().await?;
    let token = token(&admin, "Uploader", &["media:write"]).await?;

    let uploaded = app
        .post("/api/v1/media")
        .header("authorization", bearer(&token))
        .header("idempotency-key", "photo-1")
        .form([("alt", "A photo")])
        .attach("file", Attachment::fake_image("photo.png", 1200, 600))
        .await
        .assert_status(201)
        .assert_json_path("original_name", "photo.png")
        .assert_json_path("mime", "image/png")
        .assert_json_path("width", 1200)
        .assert_json_path("alt", "A photo")
        .json();
    let id = uploaded["id"].as_u64().unwrap();
    let media = Media::find(id).await?.expect("in the library");
    assert_eq!(media.uploaded_by, Some(admin.id));
    assert_eq!(uploaded["urls"]["original"], media.urls().original);

    let entry = AuditLog::query()
        .filter(AuditLog::event.eq("media.uploaded"))
        .first()
        .await?
        .expect("an audit entry");
    assert_eq!(entry.actor_id, Some(admin.id));
    assert_eq!(entry.properties.unwrap()["via"], "API (Uploader)");

    app.post("/api/v1/media")
        .header("authorization", bearer(&token))
        .header("idempotency-key", "photo-1")
        .form([("alt", "A photo")])
        .attach("file", Attachment::fake_image("photo.png", 1200, 600))
        .await
        .assert_status(201)
        .assert_header("idempotent-replayed", "true")
        .assert_json_path("id", id);
    assert_eq!(Media::query().count().await?, 1, "the retry added nothing");

    app.post("/api/v1/media")
        .header("authorization", bearer(&token))
        .attach("file", Attachment::from_data(b"%PDF-1.7\n%test".to_vec(), "Report.pdf"))
        .await
        .assert_status(201)
        .assert_json_path("mime", "application/pdf")
        .assert_json_path("width", 0);

    for (name, bytes) in [
        ("page.pdf", b"<html><script>alert(1)</script>".to_vec()),
        ("logo.svg", b"<svg onload=alert(1)>".to_vec()),
        ("photo.png", b"not an image".to_vec()),
    ] {
        app.post("/api/v1/media")
            .header("authorization", bearer(&token))
            .attach("file", Attachment::from_data(bytes, name))
            .await
            .assert_unprocessable()
            .assert_header("content-type", "application/problem+json");
    }
    app.post("/api/v1/media")
        .header("authorization", bearer(&token))
        .form([("alt", "No file")])
        .await
        .assert_unprocessable();
    assert_eq!(Media::query().count().await?, 2, "nothing refused was kept");

    Ok(())
}

/// API-18: uploading needs the scope, the site allowing media to be written, and a role that may
/// manage the library.
#[laravel::test]
async fn api_18_uploads_need_the_scope_the_setting_and_the_role(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let reader = token(&admin, "Reader", &["pages:read"]).await?;
    let uploader = token(&admin, "Uploader", &["media:write"]).await?;
    let upload = |token: String| {
        app.post("/api/v1/media")
            .header("authorization", bearer(&token))
            .attach("file", Attachment::fake_image("photo.png", 40, 20))
    };

    upload(uploader.clone())
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This site doesn't allow writing media through the API.");

    allow_writing(&["media"], &["writer"]).await?;
    upload(reader)
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This token doesn't have the media:write scope.");

    // Writers edit pages but don't manage the library.
    let writer = writer().await?;
    let writers = token(&writer, "Writer", &["media:write"]).await?;
    upload(writers)
        .await
        .assert_forbidden()
        .assert_json_path("detail", "Your role no longer allows the media:write scope.");

    upload(uploader).await.assert_status(201);
    assert_eq!(Media::query().count().await?, 1);

    Ok(())
}

/// The token form offers `media:write` only to people who manage the library.
#[laravel::test]
async fn media_write_is_offered_to_those_who_manage_the_library(_app: Application) -> laravel::Result<()> {
    allow_writing(&["media"], &["writer"]).await?;
    let settings = app::modules::api::settings::ApiSettings::of_site().await?;
    for (user, expected) in [(admin().await?, true), (writer().await?, false)] {
        let offered = app::modules::api::scopes::offered_to(&user, &settings).await?;
        assert_eq!(offered.iter().any(|scope| scope.key == "media:write"), expected);
    }

    Ok(())
}
