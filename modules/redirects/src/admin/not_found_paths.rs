//! Public paths that answered 404, the most asked for first (`redirects.manage`). Each can become a
//! redirect, or be dismissed.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{NOT_FOUND_RETENTION_DAYS, NotFoundPath};

pub async fn index() -> laravel::Result<Page> {
    let paths = NotFoundPath::on_site()
        // Fixing the paths people hit most helps most; ties go to the most recent.
        .order_by(NotFoundPath::hits.desc())
        .order_by(NotFoundPath::updated_at.desc())
        .paginate(50)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "admin/not-found/Index",
        props! { paths, "retentionDays" => NOT_FOUND_RETENTION_DAYS },
    ))
}

pub async fn destroy(not_found_path: NotFoundPath) -> laravel::Result<Redirect> {
    not_found_path.delete().await?;

    Ok(Redirect::back())
}
