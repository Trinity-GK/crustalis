//! `/submissions/pictures`: images members upload for their entries (SUBMIT-4). Each goes into the
//! media library as staff uploads do, re-made from its pixels so nothing else in the file (where it
//! was taken, the camera) is kept, and counts against the member's limits.

use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;

use cms_kernel::models::User;
use cms_kernel::support::i18n;
use cms_module_media::models::Media;
use cms_module_media::support::images;
use cms_module_pages::models::Page as Item;

use crate::models::{Submission, SubmissionPicture};

/// Pictures a member may upload a day, and have in all.
pub const PER_DAY: u64 = 20;
pub const MOST: u64 = 200;
/// The space a member's pictures may take, in bytes: re-made from their pixels, an upload can
/// grow well past its 5 MB (a WebP is kept as PNG).
pub const MOST_BYTES: i64 = 250 * 1024 * 1024;
/// Their size, in kilobytes.
pub const MAX_KILOBYTES: u64 = 5 * 1024;

#[laravel::input]
#[validate(authenticated)]
pub struct NewPicture {
    #[validate(required, max_kilobytes(5120))]
    pub picture: UploadedFile,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewPicture>,
) -> laravel::Result<Redirect> {
    let mine = || SubmissionPicture::on_site().filter(SubmissionPicture::user_id.eq(user.id));
    let today = mine()
        .filter(SubmissionPicture::created_at.gt(laravel::now().minus(1.days()).timestamp()))
        .count()
        .await?;
    if today >= PER_DAY {
        invalid!(picture => say("You've uploaded :count pictures today, the most a day. Try again tomorrow.", PER_DAY));
    }
    if mine().count().await? >= MOST {
        invalid!(picture => say("You have :count pictures, the most you can keep. Delete one you don't use first.", MOST));
    }

    let bytes = input.picture.bytes().await?;
    let processed = match images::process(bytes).await {
        Ok(processed) => processed,
        Err(problem) => invalid!(picture => i18n::trans(&problem.to_string())),
    };
    let ids: Vec<u64> = mine().pluck(SubmissionPicture::media_id).await?;
    let used: i64 = Media::query()
        .filter(Media::id.is_in(ids))
        .pluck(Media::size)
        .await?
        .into_iter()
        .sum();
    let size = i64::try_from(processed.original.len()).unwrap_or(i64::MAX);
    if used.saturating_add(size) > MOST_BYTES {
        invalid!(picture => "Your pictures take up the most space you can use. Delete ones you don't use first.");
    }
    let name = file_name(input.picture.client_name());
    let media = images::store(processed, &name, None, Some(user.id)).await?;
    create!(SubmissionPicture {
        user_id: user.id,
        media_id: media.id,
    })
    .await?;
    inertia::flash("toast", "Picture uploaded.")?;

    Ok(Redirect::back())
}

/// Deletes one of the member's pictures, unless one of their entries shows it.
pub async fn destroy(Authenticated(user): Authenticated<User>, Params(id): Params<u64>) -> laravel::Result<Redirect> {
    let picture = SubmissionPicture::on_site()
        .filter(SubmissionPicture::user_id.eq(user.id))
        .filter(SubmissionPicture::media_id.eq(id))
        .first()
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let media = Media::query()
        .find(picture.media_id)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    if used(user.id, &media).await? {
        invalid!(picture => "One of your entries shows this picture: take it out of the entry first.");
    }
    remove(&media).await?;
    inertia::flash("toast", "Picture deleted.")?;

    Ok(Redirect::back())
}

/// Deletes a member's picture: its files and its library entry (its `submission_pictures` row goes
/// with it).
pub async fn remove(media: &Media) -> laravel::Result<()> {
    let deleted = match storage::disk(&media.disk) {
        Ok(disk) => disk.delete_directory(&format!("media/{}", media.directory)).await,
        Err(error) => Err(error),
    };
    // A file left behind is only wasted space; the library entry must go either way.
    if let Err(error) = deleted {
        tracing::warn!(%error, media = media.id, "couldn't delete a member's picture");
    }
    Media::query().filter(Media::id.eq(media.id)).delete().await?;
    Ok(())
}

/// Whether one of `user_id`'s entries shows `media`, in a field or its Markdown.
async fn used(user_id: u64, media: &Media) -> laravel::Result<bool> {
    let page_ids: Vec<u64> = Submission::on_site()
        .filter(Submission::user_id.eq(user_id))
        .get()
        .await?
        .iter()
        .map(|submission| submission.page_id)
        .collect();
    let items = Item::on_site().filter(Item::id.is_in(page_ids)).get().await?;
    let directory = format!("media/{}/", media.directory);
    Ok(items.iter().any(|item| {
        let kind = cms_module_pages::support::content_types::of(item);
        kind.media_ids(item).contains(&media.id)
            || item.body.contains(&directory)
            || item.fields.as_deref().is_some_and(|fields| fields.contains(&directory))
    }))
}

/// The uploaded file's own name, kept short and to what a library list can show.
fn file_name(client: &str) -> String {
    let name: String = client
        .chars()
        .filter(|character| !character.is_control() && !matches!(character, '/' | '\\'))
        .take(100)
        .collect();
    match name.trim() {
        "" => "picture".to_owned(),
        name => name.to_owned(),
    }
}

fn say(text: &str, count: u64) -> String {
    i18n::translate_with(&i18n::current(), text, &[("count", &count.to_string())])
}
