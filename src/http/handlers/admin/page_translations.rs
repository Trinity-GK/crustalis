//! A page's translation into one language: save it (create or replace) or remove it.

use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::admin::pages;
use crate::http::precognition::Form;
use crate::models::{Page as CmsPage, PageChange, PagePolicy, PageTranslation, Proposal, User};
use crate::support::audit::Entry;
use crate::support::content_cache;
use crate::support::i18n::LocaleConfig;

#[laravel::input]
#[validate(authorize(PagePolicy::update, route("page")))]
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
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    page: CmsPage,
    Params((_, locale)): Params<(u64, String)>,
    Form(input): Form<TranslationInput>,
) -> laravel::Result<Redirect> {
    let locale = translatable(&locale)?;

    let slug_taken = PageTranslation::query()
        .filter(
            PageTranslation::locale.eq(&locale)
                & PageTranslation::slug.eq(&input.slug)
                & PageTranslation::page_id.ne(page.id),
        )
        .exists()
        .await?;
    if slug_taken {
        invalid!(slug => "The slug has already been taken.");
    }

    if user.can(PagePolicy::edits_need_approval, &page).await? {
        PageChange::propose(
            &page,
            &locale,
            user.id,
            Proposal {
                title: &input.title,
                slug: &input.slug,
                excerpt: input.excerpt.clone(),
                body: &input.body,
            },
        )
        .await?;

        Entry::new(
            "page.changes_proposed",
            format!("Sent the {locale} translation of “{}” for approval", page.title),
        )
        .by(user.id)
        .on("page", page.id)
        .with(json!({ "locale": locale }))
        .record()
        .await;

        inertia::flash("toast", "Your changes were sent for approval.")?;

        return Ok(redirect!(pages::edit, &page));
    }

    PageTranslation::save(
        &page,
        &locale,
        &input.title,
        &input.slug,
        input.excerpt.clone(),
        &input.body,
    )
    .await?;

    Entry::new(
        "page.translated",
        format!("Saved the {locale} translation of “{}”", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .with(json!({ "locale": locale }))
    .record()
    .await;

    inertia::flash("toast", "Translation saved.")?;

    Ok(redirect!(pages::edit, &page))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    page: CmsPage,
    Params((_, locale)): Params<(u64, String)>,
) -> laravel::Result<Redirect> {
    user.authorize(PagePolicy::update, &page).await?;
    let locale = translatable(&locale)?;

    // Removing a live translation changes the live site, which only publishers may do...
    laravel::abort_if(user.can(PagePolicy::edits_need_approval, &page).await?, 403)?;

    PageTranslation::query()
        .filter(PageTranslation::page_id.eq(page.id) & PageTranslation::locale.eq(&locale))
        .delete()
        .await?;
    // A bulk delete skips model events, so the public site's cache is told directly...
    content_cache::changed().await?;

    Entry::new(
        "page.translation_deleted",
        format!("Removed the {locale} translation of “{}”", page.title),
    )
    .by(user.id)
    .on("page", page.id)
    .with(json!({ "locale": locale }))
    .record()
    .await;

    inertia::flash("toast", "Translation removed.")?;

    Ok(redirect!(pages::edit, &page))
}

/// Only supported languages other than the default (which is the page itself) take translations.
fn translatable(locale: &str) -> laravel::Result<String> {
    let config = laravel::config().section::<LocaleConfig>().clone();
    let locale = locale.to_lowercase();

    laravel::abort_unless(config.is_supported(&locale) && locale != config.content_default(), 404)?;

    Ok(locale)
}
