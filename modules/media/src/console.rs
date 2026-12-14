use laravel::console::{Console, command};
use laravel::model::update;
use laravel::storage;

use crate::models::Media;
use crate::support::images;

/// Make the blurred placeholder for images uploaded before placeholders existed. Safe to run again:
/// it only touches images without one, and skips (with a warning) any whose file can't be read.
#[command("media:placeholders")]
pub async fn placeholders(console: &mut Console) -> laravel::Result<()> {
    let missing: Vec<Media> = Media::query()
        .filter(Media::placeholder.is_null())
        .get()
        .await?
        .into_iter()
        .filter(Media::is_image)
        .collect();

    let mut made = 0;
    for mut media in missing {
        // The thumbnail is plenty for a 16 px placeholder, and quick to decode.
        let bytes = match storage::disk(&media.disk)?
            .get_with_limit(&media.path("thumb"), 16 * 1024 * 1024)
            .await
        {
            Ok(bytes) => bytes.to_vec(),
            Err(error) => {
                console.warn(format!("Skipped {} ({}): {error}", media.original_name, media.id));
                continue;
            }
        };

        match images::placeholder(bytes, media.crop()).await {
            Ok(placeholder) => {
                update!(media {
                    placeholder: Some(placeholder)
                })
                .await?;
                made += 1;
            }
            Err(error) => console.warn(format!("Skipped {} ({}): {error}", media.original_name, media.id)),
        }
    }

    console.info(format!("Made {made} placeholder(s)."));

    Ok(())
}
