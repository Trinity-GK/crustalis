//! The media module: the library's permission, what it adds to the overview, the data export and
//! the AI tools, and the migrations it took from the kernel in 2.0.

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

mod image_extras;
mod image_sizes;
#[cfg(module = "admin")]
mod media_folders;
mod media_framing;
mod responsive_images;
#[cfg(module = "admin")]
mod storage;
#[cfg(module = "admin")]
mod uploads;

use app::models::User;
use app::testing::{staff_with, sudo};
use cms_module_media::models::Media;
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn photo(name: &str, uploaded_by: Option<u64>) -> laravel::Result<Media> {
    create!(Media {
        uploaded_by: uploaded_by,
        disk: "public",
        directory: format!("01{}", name.replace(['.', ' '], "")),
        original_name: name,
        mime: "image/jpeg",
        size: 1000i64,
        width: 800,
        height: 600,
    })
    .await
}

/// MEDIA-6: Admin → Media and every change to the library need `media.manage`; the editors'
/// picker needs a pages permission instead.
#[cfg(module = "admin")]
#[laravel::test]
async fn media_6_the_library_needs_its_permission(app: Application) -> laravel::Result<()> {
    let manager = staff_with(&["admin.access", "media.manage"]).await?;
    let writer = staff_with(&["admin.access", "pages.edit"]).await?;
    let customer = User::factory().create().await?;

    app.get("/admin/media")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/media/Index");
    app.get("/admin/media").await.assert_redirect_to("/login");
    app.get("/admin/media").acting_as(&writer).await.assert_forbidden();
    app.get("/admin/media").acting_as(&customer).await.assert_forbidden();
    app.post("/admin/media-folders")
        .acting_as(&writer)
        .json(json!({ "name": "Holiday" }))
        .await
        .assert_forbidden();

    app.get("/admin/media-library").acting_as(&writer).await.assert_ok();
    app.get("/admin/media-library")
        .acting_as(&manager)
        .await
        .assert_forbidden();

    Ok(())
}

/// MEDIA-7: the overview counts the library's files, and its activity links open the library, for
/// those who may manage it.
#[cfg(module = "admin")]
#[laravel::test]
async fn media_7_the_overview_counts_files_and_links_to_the_library(_app: Application) -> laravel::Result<()> {
    photo("beach.jpg", None).await?;
    photo("hills.jpg", None).await?;
    let manager = staff_with(&["admin.access", "media.manage"]).await?;
    let viewer = staff_with(&["admin.access"]).await?;

    let tiles = app::modules::overview_tiles(&manager).await?;
    let images = tiles.iter().find(|tile| tile.label == "Images").expect("an Images tile");
    assert_eq!(images.value, 2);
    assert_eq!(images.to.as_deref(), Some("/admin/media"));

    let tiles = app::modules::overview_tiles(&viewer).await?;
    let images = tiles.iter().find(|tile| tile.label == "Images").expect("an Images tile");
    assert_eq!(images.to, None);

    assert_eq!(
        app::modules::activity_link("media_folder", 1, &manager).await?.as_deref(),
        Some("/admin/media")
    );
    assert_eq!(app::modules::activity_link("media", 1, &viewer).await?, None);

    Ok(())
}

/// MEDIA-8 (GDPR-1): a person's uploads are in their data export, under the module's name.
#[cfg(module = "accounts")]
#[laravel::test]
async fn media_8_uploads_are_in_the_data_export(app: Application) -> laravel::Result<()> {
    let user = User::factory().editor().with_two_factor().create().await?;
    photo("mine.jpg", Some(user.id)).await?;
    photo("theirs.jpg", None).await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    let uploaded = data["modules"]["media"]["uploaded"].as_array().cloned().unwrap_or_default();
    assert_eq!(uploaded.len(), 1);
    assert_eq!(uploaded[0]["name"], "mine.jpg");

    Ok(())
}

/// MEDIA-9: the assistant lists files and edits alt text and captions, only with `media.manage`.
#[laravel::test]
async fn media_9_tools_list_files_and_edit_alt_text(_app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let media = photo("beach.jpg", None).await?;
    photo("hills.jpg", None).await?;

    let writer = staff_with(&["admin.access", "pages.edit"]).await?;
    assert!(
        app::tools::call(&writer, &config, false, "media_list", json!({}))
            .await
            .is_err()
    );

    let manager = staff_with(&["admin.access", "media.manage"]).await?;
    let missing = app::tools::call(&manager, &config, false, "media_list", json!({ "missing_alt": true }))
        .await
        .unwrap();
    assert_eq!(missing["total"], 2);
    let found = app::tools::call(&manager, &config, false, "media_list", json!({ "search": "beach" }))
        .await
        .unwrap();
    assert_eq!(found["items"][0]["id"], media.id);

    let too_long = app::tools::call(
        &manager,
        &config,
        true,
        "media_update",
        json!({ "id": media.id, "alt": "x".repeat(256) }),
    )
    .await;
    assert!(too_long.is_err());

    app::tools::call(
        &manager,
        &config,
        true,
        "media_update",
        json!({ "id": media.id, "alt": "A sandy beach" }),
    )
    .await
    .unwrap();
    let saved = Media::find(media.id).await?.unwrap();
    assert_eq!(saved.alt.as_deref(), Some("A sandy beach"));
    let missing = app::tools::call(&manager, &config, false, "media_list", json!({ "missing_alt": true }))
        .await
        .unwrap();
    assert_eq!(missing["total"], 1);

    Ok(())
}

/// What the kernel's `create_content_and_token_tables` and `media_per_site` did for media before
/// 2.0.
const TAKEN_FROM_THE_KERNEL: [&str; 2] = [
    "2026_12_07_000003_create_media_table",
    "2026_12_22_000003_media_and_folders_per_site",
];

/// MEDIA-10: upgrading to 2.0, the media migrations taken from the kernel do nothing where the old
/// ones already ran.
#[laravel::test]
async fn media_10_migrations_taken_from_the_kernel_skip_what_an_older_install_has(
    app: Application,
) -> laravel::Result<()> {
    photo("kept.jpg", None).await?;
    // An install from before 2.0 ran the kernel's versions and none of these.
    db::table("migrations")
        .filter(col("migration").is_in(TAKEN_FROM_THE_KERNEL))
        .delete()
        .await?;

    app.command("migrate").await.assert_successful();

    let ran: Vec<String> = db::table("migrations")
        .filter(col("migration").is_in(TAKEN_FROM_THE_KERNEL))
        .pluck("migration")
        .await?;
    assert_eq!(ran.len(), TAKEN_FROM_THE_KERNEL.len(), "ran: {ran:?}");
    assert_eq!(Media::query().count().await?, 1, "the library is untouched");

    Ok(())
}

/// The library's audit entries have Japanese patterns, from the module's own catalog.
#[laravel::test]
async fn media_audit_entries_are_translated(_app: Application) {
    for description in [
        "Edited the alt text or caption of “photo.jpg”",
        "Deleted photo.png",
        "Uploaded photo.png",
        "Changed the framing of photo.png",
        "Created the media folder Events",
        "Renamed the media folder Events to Parties",
        "Moved the media folder Events",
        "Saved the media folder Events",
        "Deleted the media folder Events",
        "Moved 3 file(s) to Events",
        "Moved 1 file(s) to the top level",
    ] {
        let translated = app::support::i18n::translate("ja", description);
        assert_ne!(translated, description, "no Japanese pattern for “{description}”");
    }
}
