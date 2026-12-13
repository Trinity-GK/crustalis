use laravel::db::seeder;

/// Seeds sample content only, through each module's `Module::seed` (the pages module's welcome
/// page). Create your first admin with `laravel user:create-admin`...
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    crate::modules::seed().await
}

mod demo;
mod showcase;

pub use demo::{DEMO_PASSWORD, demo};
pub use showcase::showcase;
