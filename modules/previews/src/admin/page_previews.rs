//! Shareable preview links for a page's or post's draft, made and revoked from its form. The link
//! is shown once, as a flash, since only its hash is stored.

use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{PREVIEW_LIFETIMES, PagePreview};
use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::seo;
use cms_module_pages::models::{Page, PagePolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct NewPreview {
    /// 1, 7 or 30.
    days: i64,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Form(input): Form<NewPreview>,
) -> laravel::Result<Redirect> {
    let (_, link) = share(&user, &page, input.days).await?;
    inertia::flash("previewLink", link)?;
    inertia::flash("toast", "Preview link created.")?;

    Ok(Redirect::back())
}

/// Makes a link to `page`'s draft that lasts `days` (1, 7 or 30), for someone who may edit it.
/// Returns the link, which can't be shown again: only its hash is kept.
pub(crate) async fn share(user: &User, page: &Page, days: i64) -> laravel::Result<(PagePreview, String)> {
    user.authorize(PagePolicy::update, page).await?;
    if page.is_trashed() {
        laravel::abort!(404);
    }
    if !PREVIEW_LIFETIMES.contains(&days) {
        invalid!(days => "Choose 1, 7 or 30 days.");
    }

    let (preview, token) = PagePreview::issue(page.id, user.id, days).await?;

    Entry::new("preview.created", format!("Shared a preview of “{}”", page.title))
        .by(user.id)
        .on("page", page.id)
        .with(json!({ "preview": preview.id, "days": days }))
        .record()
        .await;

    Ok((preview, format!("{}/preview/{token}", seo::site_base())))
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Params((_, preview_id)): Params<(u64, u64)>,
) -> laravel::Result<Redirect> {
    user.authorize(PagePolicy::update, &page).await?;
    let Some(preview) = PagePreview::find(preview_id)
        .await?
        .filter(|preview| preview.page_id == page.id)
    else {
        laravel::abort!(404);
    };

    preview.delete().await?;

    Entry::new("preview.revoked", format!("Revoked a preview of “{}”", page.title))
        .by(user.id)
        .on("page", page.id)
        .with(json!({ "preview": preview_id }))
        .record()
        .await;

    inertia::flash("toast", "Preview link revoked.")?;

    Ok(Redirect::back())
}

/// The page's links still in force, with who made each, for its form.
#[derive(serde::Serialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PreviewLink {
    pub id: u64,
    pub created_by: Option<String>,
    #[ts(type = "string")]
    pub created_at: laravel::time::Timestamp,
    #[ts(type = "string")]
    pub expires_at: laravel::time::Timestamp,
}

pub async fn listed(page_id: u64) -> laravel::Result<Vec<PreviewLink>> {
    let mut links = Vec::new();
    for preview in PagePreview::of(page_id).await? {
        let created_by = match preview.created_by {
            Some(id) => User::find(id).await?.map(|user| user.name),
            None => None,
        };
        links.push(PreviewLink {
            id: preview.id,
            created_by,
            created_at: preview.created_at,
            expires_at: preview.expires_at,
        });
    }
    Ok(links)
}
