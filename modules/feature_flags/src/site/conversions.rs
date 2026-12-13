use laravel::prelude::*;
use serde_json::json;

use crate::results;

#[laravel::input]
#[validate(anyone)]
pub struct Conversion {
    #[validate(required, max_length(64))]
    experiment: String,
}

/// `POST /feature-flags/conversions`
pub async fn store(Valid(conversion): Valid<Conversion>) -> laravel::Result<Json<serde_json::Value>> {
    let counted = results::record(&conversion.experiment, None).await?;
    Ok(Json(json!({ "counted": counted })))
}
