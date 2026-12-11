use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Page, PageStatus};

/// Seeds sample content only. Create your first admin with `laravel user:create-admin`...
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    if Page::first_where(Page::slug.eq("welcome")).await?.is_none() {
        create!(Page {
            title: "Welcome",
            slug: "welcome",
            excerpt: "Your new Laravel Rust CMS is up and running.",
            body: "This page was created by the database seeder.\n\nLog in as an editor or admin to edit it from the admin panel.",
            status: PageStatus::Published,
            published_at: laravel::now(),
        })
        .await?;
    }

    Ok(())
}

mod demo;
mod showcase;

pub use demo::{DEMO_PASSWORD, demo};
pub use showcase::showcase;
