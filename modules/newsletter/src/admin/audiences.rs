//! Audiences saved by name in the campaign editor, to pick again in other campaigns. Saving under a
//! name the site has already replaces that one.

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;

use super::campaigns::{checked_audience, checked_locale};
use crate::models::{Audience, SavedAudience};
use cms_kernel::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct SavedAudienceInput {
    #[validate(required, max_length(80))]
    name: String,
    #[serde(default)]
    #[validate(max_length(16))]
    locale: Option<String>,
    #[serde(default)]
    audience: Option<Audience>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<SavedAudienceInput>,
) -> laravel::Result<Redirect> {
    let name = input.name.trim();
    let locale = checked_locale(input.locale.as_deref())?;
    let filter = serde_json::to_string(&checked_audience(input.audience).await?)?;

    let saved = match SavedAudience::on_site()
        .filter(SavedAudience::name.eq(name))
        .first()
        .await?
    {
        Some(mut saved) => {
            update!(saved {
                locale: locale,
                filter: filter
            })
            .await?;
            saved
        }
        None => {
            create!(SavedAudience {
                name: name,
                locale: locale,
                filter: filter,
            })
            .await?
        }
    };
    super::record(
        &user,
        "newsletter.audience_saved",
        format!("Saved the audience “{}”", saved.name),
        Some(("newsletter_audience", saved.id)),
    )
    .await;
    inertia::flash("toast", "Audience saved.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    saved_audience: SavedAudience,
) -> laravel::Result<Redirect> {
    super::record(
        &user,
        "newsletter.audience_deleted",
        format!("Deleted the audience “{}”", saved_audience.name),
        Some(("newsletter_audience", saved_audience.id)),
    )
    .await;
    saved_audience.delete().await?;
    inertia::flash("toast", "Audience deleted.")?;

    Ok(Redirect::back())
}
