//! The focal point and crop of a media-library image (see `Media::crop`). Values are percentages of
//! the original, clamped here so nothing outside the image is ever stored; the file itself is never
//! cut, so clearing the crop brings the whole image back.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;

use crate::models::Media;
use crate::support::images::{self, Crop};
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;

#[laravel::input]
#[validate(authenticated)]
pub struct Framing {
    focal_x: Option<f64>,
    focal_y: Option<f64>,
    crop_x: Option<f64>,
    crop_y: Option<f64>,
    crop_width: Option<f64>,
    crop_height: Option<f64>,
    #[validate(one_of("1:1", "4:3", "3:2", "16:9", "9:16", "3:4", "2:3"))]
    crop_aspect: Option<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut media: Media,
    Valid(input): Valid<Framing>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can_do(crate::MANAGE).await?, 403)?;
    laravel::abort_unless(media.is_image(), 404)?;
    // Another site's file gives 404 before anything on disk changes.
    cms_kernel::support::sites::ensure_library_writable(media.site_id)?;

    let focal = match (input.focal_x, input.focal_y) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Some((x.clamp(0.0, 100.0), y.clamp(0.0, 100.0))),
        (None, None) => None,
        _ => invalid!(focal_x => "Choose a focal point by clicking the image."),
    };

    let crop = match (input.crop_x, input.crop_y, input.crop_width, input.crop_height) {
        (Some(x), Some(y), Some(width), Some(height)) => match Crop::clamped(x, y, width, height) {
            Some(crop) if crop.is_whole() => None,
            Some(crop) => Some(crop),
            None => invalid!(crop_x => "That crop isn't inside the image."),
        },
        (None, None, None, None) => None,
        _ => invalid!(crop_x => "A crop needs its position and size."),
    };

    update!(media {
        focal_x: focal.map(|(x, _)| x),
        focal_y: focal.map(|(_, y)| y),
        crop_x: crop.map(|crop| crop.x),
        crop_y: crop.map(|crop| crop.y),
        crop_width: crop.map(|crop| crop.width),
        crop_height: crop.map(|crop| crop.height),
        crop_aspect: crop.and(input.crop_aspect.clone()),
    })
    .await?;

    // The placeholder shows the image as cropped; a file that can't be read keeps the old one.
    if let Ok(thumb) = storage::disk(&media.disk)?
        .get_with_limit(&media.path("thumb"), 16 * 1024 * 1024)
        .await
        && let Ok(placeholder) = images::placeholder(thumb.to_vec(), media.crop()).await
    {
        update!(media {
            placeholder: Some(placeholder)
        })
        .await?;
    }

    // Cached pages carry the old image URLs, which `/img` no longer serves.
    content_cache::changed().await?;

    Entry::new(
        "media.framed",
        format!("Changed the framing of {}", media.original_name),
    )
    .by(user.id)
    .on("media", media.id)
    .record()
    .await;

    inertia::flash("toast", "Framing saved.")?;

    Ok(Redirect::back())
}
