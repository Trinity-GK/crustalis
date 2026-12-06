use laravel::auth::Auth;
use laravel::inertia::{self, Page, props};

use crate::models::{Page as CmsPage, PagePolicy, User};

pub async fn show(auth: Auth<User>, page: CmsPage) -> laravel::Result<Page> {
    auth.authorize(PagePolicy::view, &page).await?;

    Ok(inertia::render("pages/Show", props! { page }))
}
