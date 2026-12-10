//! `POST /consent`: keeps what a visitor chose in the consent banner (see `support::consent`), so
//! the site can show it asked. The visitor is the random ID from their consent cookie.

use laravel::model::create;
use laravel::prelude::*;
use serde_json::json;

use crate::models::ConsentRecord;

#[laravel::input]
#[validate(anyone)]
pub struct Choice {
    #[validate(required, regex(r"\A[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\z"))]
    visitor: String,
    #[serde(default)]
    analytics: bool,
    #[serde(default)]
    marketing: bool,
    #[validate(required, max_length(16))]
    version: String,
}

pub async fn store(Valid(choice): Valid<Choice>) -> laravel::Result<Json<serde_json::Value>> {
    create!(ConsentRecord {
        visitor: &choice.visitor,
        analytics: choice.analytics,
        marketing: choice.marketing,
        version: &choice.version,
    })
    .await?;

    Ok(Json(json!({ "recorded": true })))
}
