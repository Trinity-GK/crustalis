use laravel::prelude::*;
use serde_json::json;

use crate::results;

#[laravel::input]
#[validate(anyone)]
pub struct View {
    #[validate(required, max_length(64))]
    experiment: String,
    /// How many versions the block on the page has (at most `results::MOST_VERSIONS`).
    #[validate(between(2, 10))]
    versions: i32,
}

/// `POST /feature-flags/views`
pub async fn store(Valid(view): Valid<View>) -> laravel::Result<Json<serde_json::Value>> {
    let counted = results::record(&view.experiment, Some(view.versions)).await?;
    Ok(Json(json!({ "counted": counted })))
}
