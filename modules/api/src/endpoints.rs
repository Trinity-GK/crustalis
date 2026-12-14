//! The read-only JSON API, authenticated with personal access tokens.

use laravel::prelude::*;
use serde::Serialize;

use crate::guard::require_scope;
use cms_kernel::models::User;
use cms_module_pages::models::Page as CmsPage;
use cms_module_pages::support::markdown;
use ts_rs::TS;

#[derive(Serialize, TS)]
#[ts(export, rename = "ApiUser")]
pub struct Me {
    id: u64,
    name: String,
    email: String,
    role: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[derive(TS)]
#[ts(export)]
pub struct ApiPage {
    id: u64,
    title: String,
    slug: String,
    excerpt: Option<String>,
    body_html: String,
    #[ts(type = "string | null")]
    published_at: Option<laravel::time::Timestamp>,
}

pub async fn me(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Me>> {
    require_scope(&user, "profile:read").await?;

    Ok(Json(Me {
        id: user.id,
        name: user.name,
        email: user.email,
        role: user.role,
    }))
}

pub async fn pages(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Vec<ApiPage>>> {
    require_scope(&user, "pages:read").await?;

    let pages = CmsPage::live()
        .order_by(CmsPage::published_at.desc())
        .limit(100)
        .get()
        .await?
        .into_iter()
        .map(|page| ApiPage {
            body_html: markdown::to_safe_html(&page.body),
            id: page.id,
            title: page.title,
            slug: page.slug,
            excerpt: page.excerpt,
            published_at: page.published_at,
        })
        .collect();

    Ok(Json(pages))
}
