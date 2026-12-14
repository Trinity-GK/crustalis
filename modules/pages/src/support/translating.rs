//! Saving and removing an item's translations, for the admin screens and the AI tools alike:
//! supported languages only, the editing lock, the version check, approvals, the audit log.

use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Validate, invalid};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::models::{Page, PageChange, PageLock, PagePolicy, PageTranslation, Proposal, TranslationText};
use crate::support::content_types;
use crate::support::editing::Saved;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::content_cache;

/// A translation as a form or a tool sends it.
#[derive(Debug, Clone, Deserialize, Validate)]
pub struct Translation {
    #[validate(required, max_length(255))]
    pub title: String,
    #[validate(bail, required, max_length(255), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."))]
    pub slug: String,
    #[validate(max_length(500))]
    pub excerpt: Option<String>,
    #[validate(required, max_length(100000))]
    pub body: String,
    /// The type's text fields in this language (`ContentType::check_translation`).
    #[serde(default)]
    pub fields: Map<String, Value>,
}

/// Saves `page`'s translation into `locale` as `user`. `version` is the translation's `updated_at`
/// the editor started from, and `new` says there was none then: a save over someone else's newer
/// work is refused.
pub async fn save(
    user: &User,
    page: &Page,
    locale: &str,
    translation: Translation,
    version: Option<Timestamp>,
    new: bool,
) -> laravel::Result<Saved> {
    store(user, page, locale, translation, version, new, false).await
}

/// Like [`save`], for changes made on `user`'s behalf by something that may not publish (an API
/// token without `pages:publish`): a translation of a live page waits for a publisher, even when
/// `user` could publish it. Live items of other types, which have no approvals, can't be changed.
pub async fn save_for_review(
    user: &User,
    page: &Page,
    locale: &str,
    translation: Translation,
    version: Option<Timestamp>,
    new: bool,
) -> laravel::Result<Saved> {
    store(user, page, locale, translation, version, new, true).await
}

async fn store(
    user: &User,
    page: &Page,
    locale: &str,
    mut translation: Translation,
    version: Option<Timestamp>,
    new: bool,
    review: bool,
) -> laravel::Result<Saved> {
    user.authorize(PagePolicy::update, page).await?;
    let locale = translatable(locale)?;
    crate::support::editing::refuse_unapprovable(user, page).await?;
    let held_back = review && page.is_published();
    if held_back && content_types::of(page).key != content_types::PAGE.key {
        invalid!(status => "Live posts and entries can only be changed in the editor.");
    }
    translation.slug = translation.slug.trim().to_lowercase();
    translation.validate().await?;
    check_save(page, user, &locale, version, new).await?;

    let slug_taken = PageTranslation::query()
        .filter(
            PageTranslation::site_id.eq(page.site_id)
                & PageTranslation::locale.eq(&locale)
                & PageTranslation::slug.eq(&translation.slug)
                & PageTranslation::page_id.ne(page.id),
        )
        .exists()
        .await?;
    if slug_taken {
        invalid!(slug => "The slug has already been taken.");
    }
    let fields = content_types::of(page)
        .check_translation(&translation.fields, page.id)
        .await?;

    if held_back || user.can(PagePolicy::edits_need_approval, page).await? {
        PageChange::propose(
            page,
            &locale,
            user.id,
            Proposal {
                title: &translation.title,
                slug: &translation.slug,
                excerpt: translation.excerpt.clone(),
                body: &translation.body,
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

        return Ok(Saved::Proposed);
    }

    PageTranslation::save(
        page,
        &locale,
        TranslationText {
            title: &translation.title,
            slug: &translation.slug,
            excerpt: translation.excerpt.clone(),
            body: &translation.body,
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

    Ok(Saved::Saved)
}

/// Removes `page`'s translation into `locale`. That changes the live site, so only people who may
/// publish the page can.
pub async fn remove(user: &User, page: &Page, locale: &str) -> laravel::Result<()> {
    user.authorize(PagePolicy::update, page).await?;
    let locale = translatable(locale)?;
    laravel::abort_if(user.can(PagePolicy::edits_need_approval, page).await?, 403)?;

    PageTranslation::query()
        .filter(PageTranslation::page_id.eq(page.id) & PageTranslation::locale.eq(&locale))
        .delete()
        .await?;
    // A bulk delete skips model events, so the public site's cache is told directly.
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

    Ok(())
}

/// Refuses a save that would overwrite someone else's work, as the page's own form does: while
/// another editor holds the page's lock, or when the translation changed since the form was loaded.
async fn check_save(
    page: &Page,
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
    let config = cms_kernel::support::i18n::locales();
    let locale = locale.to_lowercase();

    laravel::abort_unless(config.is_supported(&locale) && locale != config.content_default(), 404)?;

    Ok(locale)
}
