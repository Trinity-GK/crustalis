//! Uploads: only real images and documents whose content matches their type are kept.

use app::models::User;
use cms_module_media::models::Media;
use cms_module_media::support::image_sizes::PrepareImageSizes;
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::testing::prelude::*;

#[laravel::test]
async fn media_1_only_real_images_are_accepted(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/media")
        .acting_as(&editor)
        .attach("file", Attachment::fake("notes.pdf", 10))
        .await
        .assert_invalid(&["file"]);

    app.post("/admin/media")
        .acting_as(&editor)
        .form([("alt", "A test image")])
        .attach("file", Attachment::fake_image("photo.png", 2000, 1000))
        .await
        .assert_redirect();
    // Resized copies are made when a page first asks for them, not all at once on upload.
    queue.assert_not_pushed::<PrepareImageSizes>();

    let media = Media::first_where(Media::original_name.eq("photo.png")).await?.unwrap();
    assert_eq!((media.width, media.height), (2000, 1000));

    let disk = laravel::storage::disk("public")?;
    for variant in ["original", "large", "thumb"] {
        assert!(disk.exists(&media.path(variant)).await?, "{variant} is stored");
    }

    Ok(())
}

#[laravel::test]
async fn media_5_documents_are_kept_when_their_content_matches_their_type(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/media")
        .acting_as(&editor)
        .attach(
            "file",
            Attachment::from_data(
                b"%PDF-1.7
%test"
                    .to_vec(),
                "Annual Report.pdf",
            ),
        )
        .await
        .assert_redirect();

    let media = Media::first_where(Media::original_name.eq("Annual Report.pdf"))
        .await?
        .unwrap();
    assert_eq!(media.mime, "application/pdf");
    assert!(media.urls().original.ends_with("/annual-report.pdf"));
    assert!(
        laravel::storage::disk("public")?
            .exists(&media.path("original"))
            .await?
    );

    for (name, bytes) in [
        ("page.html", b"<html><script>alert(1)</script>".to_vec()),
        ("logo.svg", b"<svg onload=alert(1)>".to_vec()),
        ("invoice.pdf", b"<html>not a pdf".to_vec()),
        ("data.csv", vec![0, 1, 2, 3]),
    ] {
        app.post("/admin/media")
            .acting_as(&editor)
            .attach("file", Attachment::from_data(bytes, name))
            .await
            .assert_invalid(&["file"]);
    }

    Ok(())
}
