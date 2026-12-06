use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::models::{Page as CmsPage, PagePolicy, User};
use crate::support::markdown;

pub async fn show(auth: Auth<User>, page: CmsPage) -> laravel::Result<Page> {
    auth.authorize(PagePolicy::view, &page).await?;

    let body_html = markdown::to_safe_html(&page.body);

    Ok(inertia::render("pages/Show", props! { page, "bodyHtml" => body_html }))
}
