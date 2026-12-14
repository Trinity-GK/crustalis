//! Content over the API (`src/content.rs`): pages and posts read, written, translated and trashed
//! through the same code as the AI assistant's tools, with versions, safe retries and approvals.

use app::models::{AuditLog, Role, User};
use app::modules::api::models::{IdempotencyKey, PersonalAccessToken};
use app::modules::api::settings::ApiSettings;
use app::support::fingerprint;
use cms_module_pages::models::{Page, PageChange, PageLock, PageStatus};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// A token `name` for `user` with `scopes`, as its plain text.
pub(crate) async fn token(user: &User, name: &str, scopes: &[&str]) -> laravel::Result<String> {
    let plain = format!("cms_{}_{}", user.id, name.to_lowercase().replace(' ', "-"));
    create!(PersonalAccessToken {
        user_id: user.id,
        name,
        token_hash: fingerprint::sha256(&plain),
        prefix: "cms_test",
        abilities: serde_json::to_string(scopes)?,
    })
    .await?;
    Ok(plain)
}

/// Lets the API write pages for admins and `roles`.
async fn writing_for(roles: &[&str]) -> laravel::Result<()> {
    allow_writing(&["pages"], roles).await
}

/// Lets the API write `resources` for admins and `roles`.
pub(crate) async fn allow_writing(resources: &[&str], roles: &[&str]) -> laravel::Result<()> {
    let mut write_roles = vec!["admin".to_owned()];
    write_roles.extend(roles.iter().map(|role| (*role).to_owned()));
    ApiSettings {
        writing: true,
        resources: resources.iter().map(|resource| (*resource).to_owned()).collect(),
        write_roles,
        ..ApiSettings::default()
    }
    .save()
    .await
}

pub(crate) async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

/// May write pages, but not publish or delete them.
pub(crate) async fn writer() -> laravel::Result<User> {
    create!(Role {
        key: "writer",
        name: "Writer",
        permissions: r#"["admin.access","pages.view","pages.create","pages.edit"]"#,
    })
    .await?;
    User::factory().role("writer").with_two_factor().create().await
}

pub(crate) fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

fn etag_of(response: &laravel::testing::TestResponse) -> String {
    response
        .headers()
        .get("etag")
        .and_then(|value| value.to_str().ok())
        .expect("an ETag")
        .to_owned()
}

/// API-10: lists come newest first, at most 100 at a time, with a cursor for the next ones; one
/// item comes with its ETag, and `If-None-Match` saves sending it again.
#[laravel::test]
async fn api_10_content_is_listed_with_a_cursor_and_read_with_its_version(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let token = token(&admin, "Reader", &["pages:read"]).await?;
    let mut ids = Vec::new();
    for number in 0..5 {
        ids.push(create!(Page::factory() { slug: format!("page-{number}") }).await?.id);
    }
    create!(Page::factory().post() { slug: "a-post" }).await?;

    let first = app
        .get("/api/v1/content/page?limit=2")
        .header("authorization", bearer(&token))
        .await
        .assert_ok()
        .json();
    let listed = |page: &Value| -> Vec<u64> {
        page["items"].as_array().unwrap().iter().map(|item| item["id"].as_u64().unwrap()).collect()
    };
    assert_eq!(listed(&first), [ids[4], ids[3]]);
    let mut seen = listed(&first);
    let mut cursor = first["next_cursor"].as_str().map(str::to_owned);
    while let Some(next) = cursor {
        let page = app
            .get(format!("/api/v1/content/page?limit=2&cursor={next}"))
            .header("authorization", bearer(&token))
            .await
            .assert_ok()
            .json();
        seen.extend(listed(&page));
        cursor = page["next_cursor"].as_str().map(str::to_owned);
    }
    seen.reverse();
    assert_eq!(seen, ids, "every page once, and no post");

    app.get("/api/v1/content/page?limit=1000")
        .header("authorization", bearer(&token))
        .await
        .assert_ok()
        .assert_json_path("next_cursor", Value::Null);
    app.get("/api/v1/content/page?cursor=nonsense")
        .header("authorization", bearer(&token))
        .await
        .assert_bad_request();
    app.get("/api/v1/content/no-such-type")
        .header("authorization", bearer(&token))
        .await
        .assert_not_found()
        .assert_json_path("detail", "There's no content type \"no-such-type\".");

    let read = app
        .get(format!("/api/v1/content/page/{}", ids[0]))
        .header("authorization", bearer(&token))
        .await;
    read.assert_ok().assert_json_path("slug", "page-0");
    let etag = etag_of(&read);
    assert_eq!(etag, format!("\"{}\"", read.json()["version"].as_str().unwrap()));
    assert!(read.json()["checks"].is_array(), "the content checks come with it");

    app.get(format!("/api/v1/content/page/{}", ids[0]))
        .header("authorization", bearer(&token))
        .header("if-none-match", etag.clone())
        .await
        .assert_status(304);
    // An item of another type, or one in the trash, isn't there.
    app.get(format!("/api/v1/content/post/{}", ids[0]))
        .header("authorization", bearer(&token))
        .await
        .assert_not_found();

    Ok(())
}

/// API-11: an item made through the API is the one content_create makes, a draft unless the token
/// may publish, and the audit log says it came through the API with which token.
#[laravel::test]
async fn api_11_items_are_created_as_the_assistant_creates_them(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writing_for(&[]).await?;
    let writes = token(&admin, "Importer", &["pages:write"]).await?;
    let publishes = token(&admin, "Publisher", &["pages:write", "pages:publish"]).await?;

    let created = app
        .post("/api/v1/content/page")
        .header("authorization", bearer(&writes))
        .json(json!({ "title": "Spring sale", "body": "Everything **half** price." }))
        .await;
    created
        .assert_created()
        .assert_json_path("slug", "spring-sale")
        .assert_json_path("status", "draft");
    let id = created.json()["id"].as_u64().unwrap();
    created.assert_header("location", &format!("/api/v1/content/page/{id}"));
    assert_eq!(etag_of(&created), format!("\"{}\"", created.json()["version"].as_str().unwrap()));

    let entry = AuditLog::query()
        .filter(AuditLog::event.eq("page.created"))
        .first()
        .await?
        .expect("an audit entry");
    assert_eq!(entry.actor_id, Some(admin.id));
    assert_eq!(entry.properties.unwrap()["via"], "API (Importer)");

    // Publishing needs its own scope.
    app.post("/api/v1/content/page")
        .header("authorization", bearer(&writes))
        .json(json!({ "title": "Live now", "body": "Hi", "status": "published" }))
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This token doesn't have the pages:publish scope.");
    app.post("/api/v1/content/page")
        .header("authorization", bearer(&publishes))
        .json(json!({ "title": "Live now", "body": "Hi", "status": "published" }))
        .await
        .assert_created()
        .assert_json_path("live", true);

    // The editor's own checks still apply, in the admin forms' shape.
    app.post("/api/v1/content/page")
        .header("authorization", bearer(&writes))
        .json(json!({ "title": "Taken", "slug": "spring-sale", "body": "Hi" }))
        .await
        .assert_unprocessable()
        .assert_header("content-type", "application/problem+json")
        .assert_json_path("errors.slug.0", "The slug has already been taken.");
    app.post("/api/v1/content/page")
        .header("authorization", bearer(&writes))
        .json(json!(["not", "an", "object"]))
        .await
        .assert_unprocessable();

    Ok(())
}

/// API-12: a retry with the same Idempotency-Key gets the first answer instead of a second page;
/// the key can't be reused for a different request, and each token has its own keys.
#[laravel::test]
async fn api_12_retries_with_an_idempotency_key_make_one_page(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writing_for(&[]).await?;
    let importer = token(&admin, "Importer", &["pages:write"]).await?;
    let other = token(&admin, "Other", &["pages:write"]).await?;
    let send = |token: &str, key: &str, title: &str| {
        app.post("/api/v1/content/page")
            .header("authorization", bearer(token))
            .header("idempotency-key", key)
            .json(json!({ "title": title, "body": "Hi" }))
    };

    let first = send(&importer, "import-1", "Retried").await;
    first.assert_created();
    let again = send(&importer, "import-1", "Retried").await;
    again
        .assert_created()
        .assert_header("idempotent-replayed", "true")
        .assert_header("location", first.headers()["location"].to_str().unwrap());
    assert_eq!(again.json(), first.json());
    assert_eq!(Page::query().filter(Page::title.eq("Retried")).count().await?, 1);

    send(&importer, "import-1", "Something else")
        .await
        .assert_unprocessable()
        .assert_json_path(
            "detail",
            "This Idempotency-Key was sent with a different request. Use a new key for each new request.",
        );
    // Another token's key of the same name is its own.
    send(&other, "import-1", "From the other token").await.assert_created();
    send(&importer, "", "Empty key").await.assert_bad_request();

    // A refused request keeps no answer, so it can be fixed and sent again with its key.
    app.post("/api/v1/content/page")
        .header("authorization", bearer(&importer))
        .header("idempotency-key", "import-2")
        .json(json!({ "title": "Taken", "slug": "retried", "body": "Hi" }))
        .await
        .assert_unprocessable();
    assert!(!IdempotencyKey::query().filter(IdempotencyKey::key.eq("import-2")).exists().await?);

    // While the first request with a key runs, a retry waits; a request that died frees its key.
    let token_id = PersonalAccessToken::first_where(PersonalAccessToken::name.eq("Importer"))
        .await?
        .unwrap()
        .id;
    create!(IdempotencyKey {
        token_id,
        key: "import-3",
        fingerprint: "unfinished",
        status: 0,
    })
    .await?;
    send(&importer, "import-3", "Running")
        .await
        .assert_status(409)
        .assert_json_path("detail", "A request with this Idempotency-Key is still running.");
    app.travel(6.minutes());
    send(&importer, "import-3", "Running").await.assert_created();

    // Answers are kept a day, then pruned.
    app.travel(25.hours());
    app.command("api:prune").await.assert_successful();
    assert_eq!(IdempotencyKey::query().count().await?, 0);

    Ok(())
}

/// API-13: an update needs the version it started from: none gets 428, an old one 412, and a page
/// someone is editing in the admin 409 with who it is.
#[laravel::test]
async fn api_13_updates_never_overwrite_a_newer_edit(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writing_for(&[]).await?;
    let token = token(&admin, "Sync", &["pages:read", "pages:write"]).await?;
    let page = create!(Page::factory() { title: "Draft", slug: "draft" }).await?;
    let path = format!("/api/v1/content/page/{}", page.id);
    let etag = etag_of(app.get(&path).header("authorization", bearer(&token)).await.assert_ok());

    app.patch(&path)
        .header("authorization", bearer(&token))
        .json(json!({ "title": "No version" }))
        .await
        .assert_status(428);

    app.travel(2.seconds());
    let saved = app
        .patch(&path)
        .header("authorization", bearer(&token))
        .header("if-match", etag.clone())
        .json(json!({ "title": "Renamed" }))
        .await;
    saved
        .assert_ok()
        .assert_json_path("result", "saved")
        .assert_json_path("item.title", "Renamed")
        .assert_json_path("item.slug", "draft");
    let newer = etag_of(&saved);
    assert_ne!(newer, etag);

    app.patch(&path)
        .header("authorization", bearer(&token))
        .header("if-match", etag)
        .json(json!({ "title": "Stale" }))
        .await
        .assert_status(412)
        .assert_header("content-type", "application/problem+json");
    app.patch(&path)
        .header("authorization", bearer(&token))
        .header("if-match", "\"not a version\"")
        .json(json!({ "title": "Stale" }))
        .await
        .assert_status(412);
    assert_eq!(Page::find(page.id).await?.unwrap().title, "Renamed");

    let editor = User::factory().editor().with_two_factor().create().await?;
    create!(PageLock {
        page_id: page.id,
        user_id: editor.id,
    })
    .await?;
    app.patch(&path)
        .header("authorization", bearer(&token))
        .header("if-match", "*")
        .json(json!({ "title": "Locked" }))
        .await
        .assert_status(409)
        .assert_json_path(
            "detail",
            format!("{} is editing this in the admin. Try again when they're done.", editor.name),
        );

    Ok(())
}

/// API-14: a token without `pages:publish` never changes what visitors see: its edits to a live
/// page wait for approval, even when its owner could publish them, and it can't change a status.
#[laravel::test]
async fn api_14_tokens_without_publish_send_live_changes_for_approval(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writing_for(&[]).await?;
    let token = token(&admin, "Drafts", &["pages:write"]).await?;
    let page = create!(Page::factory().published() { title: "Live", slug: "live" }).await?;
    let path = format!("/api/v1/content/page/{}", page.id);

    app.patch(&path)
        .header("authorization", bearer(&token))
        .header("if-match", "*")
        .json(json!({ "title": "Better title" }))
        .await
        .assert_ok()
        .assert_json_path("result", "sent_for_approval")
        .assert_json_path("item.title", "Live")
        .assert_json_path("item.pending_changes", 1);
    let change = PageChange::first_where(PageChange::page_id.eq(page.id)).await?.expect("a proposal");
    assert_eq!(change.title, "Better title");

    app.patch(&path)
        .header("authorization", bearer(&token))
        .header("if-match", "*")
        .json(json!({ "status": "draft" }))
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This token doesn't have the pages:publish scope.");
    // Sending the status it already has changes nothing, so it needs no scope.
    app.patch(&path)
        .header("authorization", bearer(&token))
        .header("if-match", "*")
        .json(json!({ "status": "published", "excerpt": "Short" }))
        .await
        .assert_ok()
        .assert_json_path("result", "sent_for_approval");

    // So does a translation of it.
    app.put(format!("{path}/translations/ja"))
        .header("authorization", bearer(&token))
        .json(json!({ "title": "ライブ", "slug": "raibu", "body": "本文" }))
        .await
        .assert_ok()
        .assert_json_path("result", "sent_for_approval")
        .assert_json_path("translation", Value::Null);
    assert!(
        PageChange::query()
            .filter(PageChange::page_id.eq(page.id) & PageChange::locale.eq("ja"))
            .exists()
            .await?
    );

    let page = Page::find(page.id).await?.unwrap();
    assert_eq!((page.title.as_str(), page.status), ("Live", PageStatus::Published));

    Ok(())
}

/// API-15: the four-way rule for writes: writing off, a missing scope, a missing permission and a
/// rule in the content each refuse with their own answer, and none changes anything.
#[laravel::test]
async fn api_15_each_reason_to_refuse_a_write_has_its_own_answer(app: Application) -> laravel::Result<()> {
    let writer = writer().await?;
    let reader = token(&writer, "Reader", &["pages:read"]).await?;
    let writes = token(&writer, "Writer", &["pages:write"]).await?;
    let deletes = token(&writer, "Cleaner", &["pages:delete"]).await?;
    let page = create!(Page::factory().published() { title: "Live", slug: "live" }).await?;
    let path = format!("/api/v1/content/page/{}", page.id);
    let create = |token: &str| {
        app.post("/api/v1/content/page")
            .header("authorization", bearer(token))
            .json(json!({ "title": "New", "body": "Hi" }))
    };

    create(&writes)
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This site doesn't allow writing pages through the API.");
    writing_for(&["writer"]).await?;
    create(&reader)
        .await
        .assert_forbidden()
        .assert_json_path("detail", "This token doesn't have the pages:write scope.");
    app.delete(&path)
        .header("authorization", bearer(&deletes))
        .await
        .assert_forbidden()
        .assert_json_path("detail", "Your role no longer allows the pages:delete scope.");
    // A writer's edits to a live page wait for approval, as in the admin.
    app.patch(&path)
        .header("authorization", bearer(&writes))
        .header("if-match", "*")
        .json(json!({ "body": "Changed" }))
        .await
        .assert_ok()
        .assert_json_path("result", "sent_for_approval");
    create(&writes).await.assert_created();

    assert_eq!(Page::query().filter(Page::title.eq("New")).count().await?, 1);
    assert!(Page::find(page.id).await?.unwrap().deleted_at.is_none());

    Ok(())
}

/// API-16: translations are put whole; replacing one needs its version, as in the editor.
#[laravel::test]
async fn api_16_translations_are_created_and_replaced_with_their_version(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writing_for(&[]).await?;
    let token = token(&admin, "Translator", &["pages:write", "pages:publish"]).await?;
    let page = create!(Page::factory() { title: "About", slug: "about" }).await?;
    let path = format!("/api/v1/content/page/{}/translations/ja", page.id);
    let body = json!({ "title": "概要", "slug": "gaiyou", "body": "本文" });

    let created = app
        .put(&path)
        .header("authorization", bearer(&token))
        .json(body.clone())
        .await;
    created
        .assert_ok()
        .assert_json_path("result", "saved")
        .assert_json_path("translation.title", "概要");
    let version = etag_of(&created);

    // Without its version, an existing translation isn't replaced.
    app.put(&path)
        .header("authorization", bearer(&token))
        .json(body.clone())
        .await
        .assert_status(412);
    app.travel(2.seconds());
    app.put(&path)
        .header("authorization", bearer(&token))
        .header("if-match", version)
        .json(json!({ "title": "会社概要", "slug": "gaiyou", "body": "本文" }))
        .await
        .assert_ok()
        .assert_json_path("translation.title", "会社概要");
    // A language the site doesn't have isn't there to translate into.
    app.put(format!("/api/v1/content/page/{}/translations/xx", page.id))
        .header("authorization", bearer(&token))
        .json(body)
        .await
        .assert_not_found();

    Ok(())
}

/// API-17: deleting moves an item to the trash, and with `If-Match` only if nobody changed it.
#[laravel::test]
async fn api_17_items_go_to_the_trash(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writing_for(&[]).await?;
    let token = token(&admin, "Cleaner", &["pages:read", "pages:delete"]).await?;
    let page = create!(Page::factory() { slug: "old" }).await?;
    let path = format!("/api/v1/content/page/{}", page.id);

    app.delete(&path)
        .header("authorization", bearer(&token))
        .header("if-match", "\"2001-01-01T00:00:00Z\"")
        .await
        .assert_status(412);
    let etag = etag_of(&app.get(&path).header("authorization", bearer(&token)).await);
    app.delete(&path)
        .header("authorization", bearer(&token))
        .header("if-match", etag)
        .await
        .assert_ok()
        .assert_json_path("trashed.id", page.id);
    assert!(Page::find(page.id).await?.unwrap().deleted_at.is_some());
    app.get(&path).header("authorization", bearer(&token)).await.assert_not_found();

    Ok(())
}

/// Bodies over 1 MB are refused before anything reads them.
#[laravel::test]
async fn api_writes_take_bodies_up_to_a_megabyte(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    writing_for(&[]).await?;
    let token = token(&admin, "Bulk", &["pages:write"]).await?;

    app.post("/api/v1/content/page")
        .header("authorization", bearer(&token))
        .json(json!({ "title": "Huge", "body": "x".repeat(1024 * 1024 + 1) }))
        .await
        .assert_status(413);
    assert_eq!(Page::query().filter(Page::title.eq("Huge")).count().await?, 0);

    Ok(())
}
