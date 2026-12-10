//! A page's translation into one language: save it (create or replace) or remove it.

use laravel::inertia;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde_json::json;

use crate::http::handlers::admin::pages;
use crate::http::precognition::Form;
use crate::models::{
    Page as CmsPage, PageChange, PageLock, PagePolicy, PageTranslation, Proposal, TranslationText, User,
};
use crate::support::audit::Entry;
use crate::support::{content_cache, content_types};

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
    let locale = translatable(&locale)?;
    pages::refuse_unapprovable(&user, &page).await?;
    check_save(&page, &user, &locale, input.version, input.new).await?;

    let slug_taken = PageTranslation::query()
        .filter(
            PageTranslation::site_id.eq(page.site_id)
                & PageTranslation::locale.eq(&locale)
                & PageTranslation::slug.eq(&input.slug)
                & PageTranslation::page_id.ne(page.id),
        )
        .exists()
        .await?;
    if slug_taken {
        invalid!(slug => "The slug has already been taken.");
    }
    let fields = content_types::of(&page).check_translation(&input.fields)?;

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
                fields: Some(fields.clone().unwrap_or_else(|| "{}".to_owned())),
                module_fields: None,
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

        return Ok(pages::editor(&page));
    }

    PageTranslation::save(
        &page,
        &locale,
        TranslationText {
            title: &input.title,
            slug: &input.slug,
            excerpt: input.excerpt.clone(),
            body: &input.body,
            fields,
        },
        Some(user.id),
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

    Ok(pages::editor(&page))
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

    Ok(pages::editor(&page))
}

/// Refuses a save that would overwrite someone else's work, as the page's own form does: while
/// another editor holds the page's lock, or when the translation changed since the form was loaded.
async fn check_save(
    page: &CmsPage,
    user: &User,
    locale: &str,
    version: Option<Timestamp>,
    new: bool,
) -> laravel::Result<()> {
    if PageLock::other_holder(page, user).await?.is_some() {
        invalid!(lock => "Someone else is editing this page. Take over before saving.");
    }
    if version.is_none() && !new {
        return Ok(());
    }

    let current = PageTranslation::query()
        .filter(PageTranslation::page_id.eq(page.id) & PageTranslation::locale.eq(locale))
        .first()
        .await?;
    // Two people adding the first translation at once: the second would replace the first's.
    if new && current.is_some() {
        invalid!(version => "Someone else added this translation after you opened it. Copy your changes, load the latest version and save again.");
    }
    if current.is_some_and(|current| Some(current.updated_at) != version) {
        invalid!(version => "Someone else saved this translation after you opened it. Copy your changes, load the latest version and save again.");
    }

    Ok(())
}

/// Only supported languages other than the default (which is the page itself) take translations.
fn translatable(locale: &str) -> laravel::Result<String> {
    let config = crate::support::i18n::locales();
    let locale = locale.to_lowercase();

    laravel::abort_unless(config.is_supported(&locale) && locale != config.content_default(), 404)?;

    Ok(locale)
}
