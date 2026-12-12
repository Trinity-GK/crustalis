//! The live count in the campaign editor: how many confirmed subscribers an audience has.

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::delivery::audience;
use crate::models::Audience;
use cms_kernel::support::sites;

#[laravel::input]
#[validate(authenticated)]
pub struct AudienceInput {
    #[serde(default)]
    #[validate(max_length(16))]
    locale: Option<String>,
    #[serde(default)]
    audience: Option<Audience>,
}

pub async fn store(Valid(input): Valid<AudienceInput>) -> laravel::Result<Json<Value>> {
    let locale = input
        .locale
        .as_deref()
        .map(str::trim)
        .filter(|locale| !locale.is_empty());
    let count = audience(sites::current_id(), locale, &input.audience.unwrap_or_default())
        .count()
        .await?;

    Ok(Json(json!({ "count": count })))
}
