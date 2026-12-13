//! The editor's Checks panel: the content checks run on the fields as they're typed, saved or not.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::content_checks::{self, Draft, Problem};
use cms_kernel::support::content_types::{self, Action};

#[laravel::input]
#[validate(authenticated)]
pub struct CheckInput {
    #[serde(default)]
    #[validate(max_length(255))]
    title: String,
    #[serde(default)]
    #[validate(max_length(100000))]
    body: String,
    #[validate(max_length(500))]
    excerpt: Option<String>,
    #[validate(max_length(120))]
    seo_title: Option<String>,
    #[validate(max_length(300))]
    seo_description: Option<String>,
    seo_image_id: Option<u64>,
}

#[derive(Serialize, TS)]
#[ts(export)]
pub struct ContentCheckResult {
    problems: Vec<Problem>,
}

pub async fn store(
    user: Authenticated<User>,
    Valid(input): Valid<CheckInput>,
) -> laravel::Result<Json<ContentCheckResult>> {
    laravel::abort_unless(may_write(&user).await?, 403)?;

    let problems = content_checks::run(Draft {
        title: input.title,
        body: input.body,
        excerpt: input.excerpt,
        seo_title: input.seo_title,
        seo_description: input.seo_description,
        has_share_image: input.seo_image_id.is_some(),
        has_generated_card: cms_kernel::support::seo::draws_share_cards(),
    })
    .await?;

    Ok(Json(ContentCheckResult { problems }))
}

async fn may_write(user: &User) -> laravel::Result<bool> {
    for kind in content_types::all() {
        if kind.allows(user, Action::Create).await? || kind.allows(user, Action::Edit).await? {
            return Ok(true);
        }
    }
    Ok(false)
}
