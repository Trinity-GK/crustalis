//! "Prepare sizes" on the Media page: queues the resized copies of every image, for a site that
//! wants them ready before the first visitor asks. Otherwise `/img` makes each on first request.

use laravel::inertia;
use laravel::prelude::*;

use crate::models::Media;
use crate::support::image_sizes::PrepareImageSizes;
use cms_kernel::models::User;

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can_do(crate::MANAGE).await?, 403)?;

    let images: Vec<Media> = Media::query().filter(Media::mime.like("image/%")).get().await?;
    for media in images {
        PrepareImageSizes { media }.dispatch().await?;
    }

    inertia::flash("toast", "Preparing image sizes in the background.")?;

    Ok(Redirect::back())
}
