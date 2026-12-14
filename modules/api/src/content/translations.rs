//! `PUT /api/v1/content/{type}/{id}/translations/{locale}`: creates or replaces an item's
//! translation, as content_translate does.

use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_kernel::tools::args;
use cms_module_pages::support::translating::Translation;
use cms_module_pages::tools;

use super::{Precondition, conflict, etag, holds, if_match, located, object, result};
use crate::guard::require_scope;

/// The whole translation: `title`, `slug`, `body`, and optionally `excerpt` and the type's text
/// `fields`. Replacing one needs its `version` (from the item's `translations`) in `If-Match`;
/// without `If-Match` the translation must be new. Without `pages:publish`, a translation of a
/// live item waits for approval.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params((kind, id, locale)): Params<(String, u64, String)>,
    request: Request,
) -> laravel::Result<Response> {
    require_scope(&user, "pages:write").await?;
    let page = located(&kind, id).await?;
    let version = match if_match(&request)? {
        Precondition::Version(version) => Some(version),
        // `*` replaces whatever is saved: the current translation's version, if there is one.
        Precondition::Any => current_version(&user, id, &locale).await?,
        Precondition::Missing => None,
    };

    let mut body = object(request.json::<Value>()?)?;
    for key in ["id", "locale", "version"] {
        body.remove(key);
    }
    let translation: Translation = args(Value::Object(body))?;
    let review = !holds(&user, "pages:publish").await;

    let saved = match tools::translate_item(&user, id, &locale, translation, version, review).await {
        Ok(saved) => saved,
        Err(error) => return Err(conflict(error, &page, &user).await),
    };

    let translation = translation_of(&user, id, &locale).await?;
    let mut response = Json(json!({
        "result": result(saved),
        "locale": locale.to_lowercase(),
        "translation": translation,
    }))
    .into_response();
    if !translation.is_null() {
        response = response.with_header("etag", etag(&translation["version"]));
    }
    Ok(response)
}

/// The item's saved translation into `locale` as content_get lists it, or `null`.
async fn translation_of(user: &User, id: u64, locale: &str) -> laravel::Result<Value> {
    let item = tools::run("content_get", user, json!({ "id": id })).await?;
    let locale = locale.to_lowercase();
    Ok(item["translations"]
        .as_array()
        .and_then(|translations| {
            translations
                .iter()
                .find(|translation| translation["locale"] == locale.as_str())
        })
        .cloned()
        .unwrap_or(Value::Null))
}

async fn current_version(user: &User, id: u64, locale: &str) -> laravel::Result<Option<laravel::time::Timestamp>> {
    let translation = translation_of(user, id, locale).await?;
    Ok(serde_json::from_value(translation["version"].clone()).ok())
}
