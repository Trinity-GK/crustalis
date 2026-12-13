//! Media folders, moving files, search and filters, and where files are used.

use app::models::{Media, MediaFolder, Page, PageTranslation, Role, User};
use laravel::db::{self, values};
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

/// Can write pages (and so use the picker) but not manage media.
async fn writer() -> laravel::Result<User> {
    create!(Role {
        key: "writer",
        name: "Writer",
        permissions: r#"["admin.access","pages.view","pages.create","pages.edit"]"#,
    })
    .await?;

    User::factory().role("writer").with_two_factor().create().await
}

async fn folder(name: &str, parent: Option<u64>) -> laravel::Result<MediaFolder> {
    create!(MediaFolder {
        name: name,
        parent_id: parent
    })
    .await
}

async fn file(
    name: &str,
    mime: &str,
    (width, height): (i32, i32),
    size: i64,
    folder: Option<u64>,
) -> laravel::Result<Media> {
    create!(Media {
        disk: "public",
        directory: format!("01{}", name.replace(['.', ' '], "")),
        original_name: name,
        mime: mime,
        size: size,
        width: width,
        height: height,
        folder_id: folder,
    })
    .await
}

#[laravel::test]
async fn media_folders_1_names_are_unique_per_folder_and_folders_cant_move_into_themselves(
    app: Application,
) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/media-folders")
        .acting_as(&editor)
        .json(json!({ "name": "  Events ", "parent_id": null }))
        .await
        .assert_redirect();
    let events = MediaFolder::first_where(MediaFolder::name.eq("Events")).await?.unwrap();
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "media_folder.created", "actor_id": editor.id }),
    )
    .await;

    app.post("/admin/media-folders")
        .acting_as(&editor)
        .json(json!({ "name": "events", "parent_id": null }))
        .await
        .assert_invalid(&["name"]);
    app.post("/admin/media-folders")
        .acting_as(&editor)
        .json(json!({ "name": "a/b", "parent_id": null }))
        .await
        .assert_invalid(&["name"]);

    // The same name is fine one level down.
    app.post("/admin/media-folders")
        .acting_as(&editor)
        .json(json!({ "name": "Events", "parent_id": events.id }))
        .await
        .assert_redirect();
    let inner = MediaFolder::first_where(MediaFolder::parent_id.eq(events.id))
        .await?
        .unwrap();

    app.put(format!("/admin/media-folders/{}", events.id))
        .acting_as(&editor)
        .json(json!({ "name": "Events", "parent_id": inner.id }))
        .await
        .assert_invalid(&["parent_id"]);
    app.put(format!("/admin/media-folders/{}", events.id))
        .acting_as(&editor)
        .json(json!({ "name": "Events", "parent_id": events.id }))
        .await
        .assert_invalid(&["parent_id"]);

    let other = folder("Other", None).await?;
    app.put(format!("/admin/media-folders/{}", inner.id))
        .acting_as(&editor)
        .json(json!({ "name": "2026", "parent_id": other.id }))
        .await
        .assert_redirect();
    let moved = inner.fresh().await?.unwrap();
    assert_eq!((moved.name.as_str(), moved.parent_id), ("2026", Some(other.id)));
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "media_folder.updated", "actor_id": editor.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn media_folders_2_only_empty_folders_are_deleted_unless_contents_move_up(
    app: Application,
) -> laravel::Result<()> {
    let editor = editor().await?;
    let parent = folder("Parent", None).await?;
    let doomed = folder("Doomed", Some(parent.id)).await?;
    let child = folder("Shared name", Some(doomed.id)).await?;
    folder("Shared name", Some(parent.id)).await?;
    let photo = file("photo.jpg", "image/jpeg", (10, 10), 100, Some(doomed.id)).await?;

    app.delete(format!("/admin/media-folders/{}", doomed.id))
        .acting_as(&editor)
        .await
        .assert_invalid(&["move_contents"]);
    assert!(doomed.fresh().await?.is_some());

    app.delete(format!("/admin/media-folders/{}", doomed.id))
        .acting_as(&editor)
        .json(json!({ "move_contents": true }))
        .await
        .assert_redirect();

    assert!(doomed.fresh().await?.is_none());
    let child = child.fresh().await?.unwrap();
    assert_eq!(
        (child.parent_id, child.name.as_str()),
        (Some(parent.id), "Shared name (2)")
    );
    assert_eq!(photo.fresh().await?.unwrap().folder_id, Some(parent.id));
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "media_folder.deleted", "actor_id": editor.id }),
    )
    .await;

    let empty = folder("Empty", None).await?;
    app.delete(format!("/admin/media-folders/{}", empty.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(empty.fresh().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn media_folders_3_files_move_in_bulk_and_only_with_media_manage(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let target = folder("Target", None).await?;
    let one = file("one.jpg", "image/jpeg", (10, 10), 100, None).await?;
    let two = file("two.jpg", "image/jpeg", (10, 10), 100, None).await?;

    app.post("/admin/media/moves")
        .acting_as(&editor)
        .json(json!({ "ids": [one.id, two.id], "folder_id": target.id }))
        .await
        .assert_redirect();
    assert_eq!(one.fresh().await?.unwrap().folder_id, Some(target.id));
    assert_eq!(two.fresh().await?.unwrap().folder_id, Some(target.id));
    app.assert_database_has("audit_logs", json!({ "event": "media.moved", "actor_id": editor.id }))
        .await;

    app.post("/admin/media/moves")
        .acting_as(&editor)
        .json(json!({ "ids": [one.id], "folder_id": null }))
        .await
        .assert_redirect();
    assert_eq!(one.fresh().await?.unwrap().folder_id, None);

    app.post("/admin/media/moves")
        .acting_as(&editor)
        .json(json!({ "ids": [999_999], "folder_id": null }))
        .await
        .assert_invalid(&["ids.0"]);

    let writer = writer().await?;
    app.post("/admin/media/moves")
        .acting_as(&writer)
        .json(json!({ "ids": [two.id], "folder_id": null }))
        .await
        .assert_forbidden();
    app.post("/admin/media-folders")
        .acting_as(&writer)
        .json(json!({ "name": "Mine", "parent_id": null }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn media_folders_4_uploads_land_in_the_open_folder(app: Application) -> laravel::Result<()> {
    // The image sizes job is tested in tests/image_sizes.rs; inline it's too slow for CI.
    let _queue = queue::fake();
    storage::fake("public")?;
    let editor = editor().await?;
    let events = folder("Events", None).await?;

    app.post("/admin/media")
        .acting_as(&editor)
        .attach("file", Attachment::fake_image("party.png", 40, 20))
        .form([("folder_id", events.id.to_string())])
        .await
        .assert_redirect();

    let uploaded = Media::first_where(Media::original_name.eq("party.png")).await?.unwrap();
    assert_eq!(uploaded.folder_id, Some(events.id));

    Ok(())
}

#[laravel::test]
async fn media_folders_5_search_filters_and_sort(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let events = folder("Events", None).await?;
    let summer = folder("Summer", Some(events.id)).await?;

    let wide = file("wide beach.jpg", "image/jpeg", (2000, 1000), 6_000_000, Some(summer.id)).await?;
    let tall = file("tall tower.png", "image/png", (500, 1000), 100_000, Some(events.id)).await?;
    let square = file("logo.png", "image/png", (300, 300), 1_000_000, None).await?;
    let pdf = file("menu.pdf", "application/pdf", (0, 0), 50_000, None).await?;
    let mut captioned = square.clone();
    laravel::model::update!(captioned {
        caption: Some("The sunset over the bay".to_owned())
    })
    .await?;

    // Without a search, a folder shows only what's filed directly in it.
    app.get("/admin/media")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("admin/media/Index")
        .has_count("folders", 2)
        .has_count("media.data", 2)
        .equals("media.data.0.id", pdf.id);
    app.get(format!("/admin/media?folder={}", events.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("media.data", 1)
        .equals("media.data.0.id", tall.id);

    // With one, it looks inside the folder's folders too.
    app.get(format!("/admin/media?folder={}&kind=image&sort=largest", events.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("media.data", 2)
        .equals("media.data.0.id", wide.id)
        .equals("media.data.1.id", tall.id);

    let only = |query: &'static str, id: u64| {
        let app = &app;
        let editor = &editor;
        async move {
            app.get(format!("/admin/media?{query}"))
                .acting_as(editor)
                .await
                .assert_inertia()
                .has_count("media.data", 1)
                .equals("media.data.0.id", id);
        }
    };
    only("search=sunset", square.id).await;
    only("search=BEACH", wide.id).await;
    only("kind=document", pdf.id).await;
    only("orientation=portrait", tall.id).await;
    only("orientation=square", square.id).await;
    only("orientation=landscape", wide.id).await;
    only("size=large", wide.id).await;
    only("kind=image&size=small", tall.id).await;

    app.get("/admin/media?sort=name&search=.")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("media.data", 4)
        .equals("media.data.0.id", square.id)
        .equals("media.data.3.id", wide.id);

    // A wildcard in the search is matched literally.
    app.get("/admin/media?search=%25")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("media.data", 0);

    // The picker gets the same filters and the folders, for anyone who can write pages.
    let writer = writer().await?;
    app.get(format!("/admin/media-library?folder={}&search=tower", events.id))
        .acting_as(&writer)
        .await
        .assert_ok()
        .assert_json_count_at("folders", 2)
        .assert_json_count_at("items", 1)
        .assert_json_path("items.0.id", tall.id);
    app.get("/admin/media").acting_as(&writer).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn media_folders_6_unused_finds_files_no_page_setting_or_share_image_uses(
    app: Application,
) -> laravel::Result<()> {
    let editor = editor().await?;
    let in_body = file("in body.jpg", "image/jpeg", (10, 10), 100, None).await?;
    let shared = file("shared.jpg", "image/jpeg", (10, 10), 100, None).await?;
    let translated = file("translated.jpg", "image/jpeg", (10, 10), 100, None).await?;
    let in_setting = file("setting.jpg", "image/jpeg", (10, 10), 100, None).await?;
    let unused = file("unused.jpg", "image/jpeg", (10, 10), 100, None).await?;

    let page = create!(Page::factory().published() {
        title: "About",
        slug: "about",
        body: format!("![Team](/storage/media/{}/large.jpg)", in_body.directory),
        seo_image_id: Some(shared.id),
    })
    .await?;
    create!(PageTranslation {
        page_id: page.id,
        locale: "ja",
        title: "概要",
        slug: "gaiyo",
        body: format!("<img src=\"/img/{}/w640.avif\">", translated.id),
    })
    .await?;
    db::table("settings")
        .insert(values! { key: "footer_text", value: format!("/storage/media/{}/thumb.jpg", in_setting.directory) })
        .await?;

    // Without the pages module, nothing reports the page's files as used.
    if !app::modules::is_installed("pages") {
        app.get("/admin/media?unused=true")
            .acting_as(&editor)
            .await
            .assert_inertia()
            .has_count("media.data", 4);
        app.get("/admin/media?search=setting")
            .acting_as(&editor)
            .await
            .assert_inertia()
            .equals("media.data.0.usages.0.label", "Setting: footer_text");
        return Ok(());
    }

    app.get("/admin/media?unused=true")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("media.data", 1)
        .equals("media.data.0.id", unused.id)
        .has_count("media.data.0.usages", 0);

    app.get("/admin/media?search=in%20body")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "About")
        .equals("media.data.0.usages.0.url", format!("/admin/pages/{}/edit", page.id));
    app.get("/admin/media?search=shared")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "About (share image)");
    app.get("/admin/media?search=translated")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "概要 (ja)");
    app.get("/admin/media?search=setting")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("media.data.0.usages.0.label", "Setting: footer_text");

    Ok(())
}

#[laravel::test]
async fn media_folders_7_alt_and_caption_save_together(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let photo = file("photo.jpg", "image/jpeg", (10, 10), 100, None).await?;

    app.put(format!("/admin/media/{}", photo.id))
        .acting_as(&editor)
        .json(json!({ "alt": "A dog", "caption": "Our office dog" }))
        .await
        .assert_redirect();

    let saved = photo.fresh().await?.unwrap();
    assert_eq!(saved.alt.as_deref(), Some("A dog"));
    assert_eq!(saved.caption.as_deref(), Some("Our office dog"));

    Ok(())
}

#[laravel::test]
async fn media_folders_8_missing_alt_finds_images_without_a_description(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let mut described = file("described.jpg", "image/jpeg", (10, 10), 100, None).await?;
    update!(described {
        alt: Some("A dog".to_owned())
    })
    .await?;
    let bare = file("bare.jpg", "image/jpeg", (10, 10), 100, None).await?;
    file("report.pdf", "application/pdf", (0, 0), 100, None).await?;

    app.get("/admin/media?no_alt=true")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("media.data", 1)
        .equals("media.data.0.id", bare.id);

    Ok(())
}
