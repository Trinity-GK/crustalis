//! Uploads on object storage behind a CDN (docs/deployment.md).

use app::models::User;
use cms_module_media::models::Media;
use laravel::http::client::Attachment;
use laravel::queue;
use laravel::storage;
use laravel::testing::prelude::*;

fn object_storage() -> Application {
    app::testing::configure()
        .with_envs([
            ("MEDIA_DISK", "s3"),
            ("MEDIA_URL", "https://cdn.example.com/"),
            ("AWS_BUCKET", "cms"),
        ])
        .create()
}

#[laravel::test(app = object_storage)]
async fn dep_1_uploads_go_to_the_media_disk_and_are_served_from_media_url(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let bucket = storage::fake("s3")?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/media")
        .acting_as(&editor)
        .form([("alt", "A photo")])
        .attach("file", Attachment::fake_image("photo.png", 1600, 900))
        .await
        .assert_redirect();

    let media = Media::first_where(Media::original_name.eq("photo.png")).await?.unwrap();
    assert_eq!(media.disk, "s3");
    bucket.assert_exists(&media.path("original")).await;
    assert_eq!(
        media.urls().large,
        format!("https://cdn.example.com/{}", media.path("large"))
    );

    Ok(())
}
