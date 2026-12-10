//! "Prepare sizes" on the Media page: queues the resized copies of every image, for a site that
//! wants them ready before the first visitor asks. Otherwise `/img` makes each on first request.

use laravel::inertia;
use laravel::prelude::*;

use crate::models::{Media, Permission, User};
use crate::support::image_sizes::PrepareImageSizes;

pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can_do(Permission::MediaManage).await?, 403)?;

    let images: Vec<Media> = Media::query().filter(Media::mime.like("image/%")).get().await?;
    for media in images {
        PrepareImageSizes { media }.dispatch().await?;
    }

    inertia::flash("toast", "Preparing image sizes in the background.")?;

    Ok(Redirect::back())
}
