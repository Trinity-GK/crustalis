//! Posts: the first content type besides pages (see `docs/content-types.md`).

use app::models::{AuditLog, Page, PageRevision, PageStatus, PageTranslation, Role, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

fn post(slug: &str) -> serde_json::Value {
    json!({
        "title": "Hello world",
        "slug": slug,
        "excerpt": "A first post.",
        "body": "Some **news**.",
        "status": "published",
        "fields": { "byline": "Ada", "reviewed_on": "2026-12-01" },
    })
}

#[laravel::test]
async fn type_1_fields_are_checked_against_the_schema(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/content/post")
        .acting_as(&editor)
        .json(post("hello"))
        .await
        .assert_redirect_contains("/admin/content/post/");

    let item = Page::first_where(Page::slug.eq("hello")).await?.unwrap();
    assert_eq!(item.content_type, "post");
    assert_eq!(
        item.fields.as_deref(),
        Some(r#"{"byline":"Ada","reviewed_on":"2026-12-01"}"#)
    );

    for (field, value) in [
        ("reviewed_on", "yesterday".to_owned()),
        ("byline", "x".repeat(121)),
        (
            "byline",
            "two
lines"
                .to_owned(),
        ),
        ("script", "<script>alert(1)</script>".to_owned()),
    ] {
        let mut input = post("other");
        input["fields"][field] = json!(value);

        app.post("/admin/content/post")
            .acting_as(&editor)
            .json(input)
            .await
            .assert_invalid(&[format!("fields.{field}").as_str()]);
    }

    assert!(Page::first_where(Page::slug.eq("other")).await?.is_none());

    // Pages have no screens here; an unknown type is a 404.
    app.get("/admin/content/page")
        .acting_as(&editor)
        .await
        .assert_not_found();
    app.get("/admin/content/event")
        .acting_as(&editor)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn type_2_each_type_has_its_own_permissions(app: Application) -> laravel::Result<()> {
    create!(Role {
        key: "pages_only",
        name: "Pages only",
        permissions: r#"["admin.access","pages.view","pages.create","pages.edit","pages.publish","pages.delete"]"#,
    })
    .await?;
    let pages_only = User::factory().role("pages_only").with_two_factor().create().await?;
    let draft = Page::factory().post().create().await?;

    app.get("/admin/content/post")
        .acting_as(&pages_only)
        .await
        .assert_forbidden();
    app.post("/admin/content/post")
        .acting_as(&pages_only)
        .json(post("nope"))
        .await
        .assert_forbidden();
    app.get(format!("/admin/content/post/{}/edit", draft.id))
        .acting_as(&pages_only)
        .await
        .assert_forbidden();
    // Page permissions don't reach posts through the page screens either, nor reveal drafts.
    app.get(format!("/blog/{}", draft.slug))
        .acting_as(&pages_only)
        .await
        .assert_not_found();

    // The editor role was given the posts permissions alongside its pages ones.
    app.get("/admin/content/post")
        .acting_as(&editor().await?)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn type_3_posts_live_on_the_blog(app: Application) -> laravel::Result<()> {
    let older = create!(Page::factory().post().published() { slug: "older", title: "Older" }).await?;
    app.travel(1.hours());
    let newer = create!(Page::factory().post().published() {
        slug: "newer",
        title: "Newer",
        fields: Some(r#"{"byline":"Ada"}"#.to_owned()),
    })
    .await?;
    create!(Page::factory().post() { slug: "draft-post" }).await?;
    create!(Page::factory().published() { slug: "a-page" }).await?;

    app.get("/blog")
        .await
        .assert_ok()
        .assert_inertia()
        .component("posts/Index")
        .has_count("posts", 2)
        .equals("posts.0.id", newer.id)
        .equals("posts.0.url", "/blog/newer")
        .equals("posts.1.id", older.id);

    app.get("/blog/newer")
        .await
        .assert_ok()
        .assert_inertia()
        .component("pages/Show")
        .equals("typeFields.0.key", "byline")
        .equals("typeFields.0.value", "Ada");

    app.get("/blog/draft-post").await.assert_not_found();
    // Each item is served at its own type's address only.
    app.get("/pages/newer").await.assert_redirect_to("/blog/newer");
    app.get("/blog/a-page").await.assert_redirect_to("/pages/a-page");

    Ok(())
}

#[laravel::test]
async fn type_4_live_posts_are_in_the_sitemap(app: Application) -> laravel::Result<()> {
    create!(Page::factory().post().published() { slug: "launch", title: "Launch day", body: "We launched." }).await?;
    create!(Page::factory().post() { slug: "secret", title: "Secret launch", body: "Not yet." }).await?;

    let sitemap = app.get("/sitemap.xml").await.assert_ok().text();
    assert!(sitemap.contains("/blog/launch</loc>"));
    assert!(sitemap.contains("/blog</loc>"));
    assert!(!sitemap.contains("secret"));

    Ok(())
}

#[laravel::test]
async fn type_5_changes_are_audited_and_live_posts_need_a_publisher(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/content/post")
        .acting_as(&editor)
        .json(post("audited"))
        .await;
    let item = Page::first_where(Page::slug.eq("audited")).await?.unwrap();

    let mut input = post("audited");
    input["title"] = json!("Renamed");
    app.put(format!("/admin/content/post/{}", item.id))
        .acting_as(&editor)
        .json(input)
        .await
        .assert_redirect_to(format!("/admin/content/post/{}/edit", item.id));

    app.delete(format!("/admin/content/post/{}", item.id))
        .acting_as(&editor)
        .await
        .assert_redirect_to("/admin/content/post");

    let events: Vec<String> = AuditLog::query()
        .filter(AuditLog::subject_type.eq("post"))
        .pluck(AuditLog::event)
        .await?;
    assert_eq!(events, ["entry.created", "entry.updated", "entry.trashed"]);
    assert!(Page::find(item.id).await?.unwrap().is_trashed());

    create!(Role {
        key: "post_writer",
        name: "Post writer",
        permissions: r#"["admin.access","posts.view","posts.create","posts.edit"]"#,
    })
    .await?;
    let writer = User::factory().role("post_writer").with_two_factor().create().await?;
    let live = create!(Page::factory().post().published() { slug: "live-one" }).await?;

    // The editor says up front that the writer can't change it, rather than failing on Save.
    app.get(format!("/admin/content/post/{}/edit", live.id))
        .acting_as(&writer)
        .await
        .assert_inertia()
        .equals("canEdit", false);
    app.get(format!("/admin/content/post/{}/edit", live.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("canEdit", true);
    app.get("/admin/content/post/create")
        .acting_as(&writer)
        .await
        .assert_inertia()
        .equals("canEdit", true);

    app.put(format!("/admin/content/post/{}", live.id))
        .acting_as(&writer)
        .json(post("live-one"))
        .await
        .assert_invalid(&["status"]);

    let mut draft = post("writers-draft");
    draft["status"] = json!("draft");
    app.post("/admin/content/post").acting_as(&writer).json(draft).await;
    let saved = Page::first_where(Page::slug.eq("writers-draft")).await?.unwrap();
    assert_eq!(saved.status, PageStatus::Draft);

    Ok(())
}

#[laravel::test]
async fn type_1_optional_fields_can_be_left_empty(app: Application) -> laravel::Result<()> {
    let mut input = post("empty-fields");
    // The admin form sends every field; the browser's empty ones arrive as "" (or null).
    input["fields"] = json!({ "byline": "", "reviewed_on": null });

    app.post("/admin/content/post")
        .acting_as(&editor().await?)
        .json(input)
        .await
        .assert_redirect_contains("/admin/content/post/");

    let item = Page::first_where(Page::slug.eq("empty-fields")).await?.unwrap();
    assert_eq!(item.fields, None);

    Ok(())
}

/// TYPE-6: posts only go through their own screens, so the pages screens' page permissions can't
/// publish, copy or delete them.
#[laravel::test]
async fn type_6_the_pages_screens_refuse_posts(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let draft = create!(Page::factory().post() { slug: "draft-post" }).await?;
    let edits = json!({ "title": "Live", "slug": "draft-post", "excerpt": "", "body": "x", "status": "published" });

    app.get(format!("/admin/pages/{}/edit", draft.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.put(format!("/admin/pages/{}", draft.id))
        .acting_as(&admin)
        .json(edits)
        .await
        .assert_not_found();
    app.post(format!("/admin/pages/{}/copies", draft.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.delete(format!("/admin/pages/{}", draft.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    assert_eq!(Page::query().filter(Page::content_type.eq("post")).count().await?, 1);
    assert_eq!(draft.fresh().await?.unwrap().status, PageStatus::Draft);

    Ok(())
}

#[laravel::test]
async fn type_7_fields_are_kept_in_revisions_and_translations(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    app.post("/admin/content/post")
        .acting_as(&editor)
        .json(post("kept"))
        .await;
    let item = Page::first_where(Page::slug.eq("kept")).await?.unwrap();

    let mut renamed = post("kept");
    renamed["fields"]["byline"] = json!("Grace");
    app.put(format!("/admin/content/post/{}", item.id))
        .acting_as(&editor)
        .json(renamed)
        .await
        .assert_redirect();

    let revision = PageRevision::first_where(PageRevision::page_id.eq(item.id))
        .await?
        .unwrap();
    assert_eq!(
        revision.fields.as_deref(),
        Some(r#"{"byline":"Ada","reviewed_on":"2026-12-01"}"#)
    );
    app.put(format!("/admin/pages/{}/revisions/{}", item.id, revision.id))
        .acting_as(&editor)
        .await
        .assert_redirect_to(format!("/admin/content/post/{}/edit", item.id));
    let restored = Page::find(item.id).await?.unwrap();
    assert_eq!(
        restored.fields.as_deref(),
        Some(r#"{"byline":"Ada","reviewed_on":"2026-12-01"}"#)
    );

    // A translation has its own text fields; the date stays the original's.
    let translate = |fields: serde_json::Value| {
        app.put(format!("/admin/pages/{}/translations/ja", item.id))
            .acting_as(&editor)
            .json(json!({ "title": "こんにちは", "slug": "konnichiwa", "body": "本文", "fields": fields }))
    };
    translate(json!({ "reviewed_on": "2026-12-02" }))
        .await
        .assert_invalid(&["fields.reviewed_on"]);
    translate(json!({ "byline": "エイダ" }))
        .await
        .assert_redirect_to(format!("/admin/content/post/{}/edit", item.id));

    let translation = PageTranslation::first_where(PageTranslation::page_id.eq(item.id))
        .await?
        .unwrap();
    assert_eq!(translation.fields.as_deref(), Some(r#"{"byline":"エイダ"}"#));

    app.get("/ja/blog/konnichiwa")
        .await
        .assert_inertia()
        .satisfies("typeFields", |fields: Vec<serde_json::Value>| {
            fields
                .iter()
                .any(|field| field["key"] == "byline" && field["value"] == "エイダ")
                && fields
                    .iter()
                    .any(|field| field["key"] == "reviewed_on" && field["value"] == "2026-12-01")
        });
    app.get("/blog/kept")
        .await
        .assert_inertia()
        .satisfies("typeFields", |fields: Vec<serde_json::Value>| {
            fields
                .iter()
                .any(|field| field["key"] == "byline" && field["value"] == "Ada")
        });

    // The editor has a tab per language, with the translation and its history.
    translate(json!({ "byline": "エイダ・L" })).await.assert_redirect();
    app.get(format!("/admin/content/post/{}/edit", item.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("translations.0.locale", "ja")
        .equals("translationRevisions.0.fields", r#"{"byline":"エイダ"}"#)
        .equals("languages.translations.0", "ja");

    Ok(())
}

#[laravel::test]
async fn type_7_writers_cant_change_live_items_through_translations_or_restores(
    app: Application,
) -> laravel::Result<()> {
    create!(Role {
        key: "post_writer",
        name: "Post writer",
        permissions: r#"["admin.access","posts.view","posts.create","posts.edit"]"#,
    })
    .await?;
    let writer = User::factory().role("post_writer").with_two_factor().create().await?;
    let live = create!(Page::factory().post().published() { slug: "live-one" }).await?;
    let revision = PageRevision::snapshot(&live, None).await?;

    // Posts have no approvals yet, so these are refused rather than left waiting unseen.
    app.put(format!("/admin/pages/{}/translations/ja", live.id))
        .acting_as(&writer)
        .json(json!({ "title": "公開", "slug": "kokai", "body": "本文" }))
        .await
        .assert_forbidden();
    app.put(format!("/admin/pages/{}/revisions/{}", live.id, revision.id))
        .acting_as(&writer)
        .await
        .assert_forbidden();
    assert_eq!(PageTranslation::query().count().await?, 0);

    Ok(())
}
