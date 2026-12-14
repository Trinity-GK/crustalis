//! A page's translation into one language: save it (create or replace) or remove it
//! (`support::translating`, which the AI tools use too).

use laravel::inertia;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::admin::pages;
use crate::models::{Page as CmsPage, PagePolicy};
use crate::support::editing::Saved;
use crate::support::translating::{self, Translation};
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;

#[laravel::input]
#[validate(authorize(PagePolicy::translate, route("page")))]
pub struct TranslationInput {
    #[validate(required, max_length(255))]
    title: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(255), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."))]
    slug: String,
    #[validate(max_length(500))]
    excerpt: Option<String>,
    #[validate(required, max_length(100000))]
    body: String,
    /// The type's text fields in this language (`ContentType::check_translation`).
    #[serde(default)]
    fields: serde_json::Map<String, serde_json::Value>,
    /// The translation's `updated_at` when the form was loaded; a save over a newer one is refused.
    #[serde(default)]
    version: Option<Timestamp>,
    /// The form was opened while there was no translation in this language yet: a save over one
    /// someone else created meanwhile is refused.
    #[serde(default)]
    new: bool,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    page: CmsPage,
    Params((_, locale)): Params<(u64, String)>,
    Form(input): Form<TranslationInput>,
) -> laravel::Result<Redirect> {
    let translation = Translation {
        title: input.title,
        slug: input.slug,
        excerpt: input.excerpt,
        body: input.body,
        fields: input.fields,
    };
    let toast = match translating::save(&user, &page, &locale, translation, input.version, input.new).await? {
        Saved::Saved => "Translation saved.",
        Saved::Proposed => "Your changes were sent for approval.",
    };
    inertia::flash("toast", toast)?;

    Ok(pages::editor(&page))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    page: CmsPage,
    Params((_, locale)): Params<(u64, String)>,
) -> laravel::Result<Redirect> {
    translating::remove(&user, &page, &locale).await?;
    inertia::flash("toast", "Translation removed.")?;

    Ok(pages::editor(&page))
}
