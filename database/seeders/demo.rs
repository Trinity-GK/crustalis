//! Demo accounts and content for trying the app locally: `laravel db:seed demo`. Every account uses
//! [`DEMO_PASSWORD`] and has no 2FA, so run with `REQUIRE_STAFF_2FA=false` to open the admin panel.
//! It refuses to run in production.

use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Role, User};

/// The password of every demo account. Local test data only.
pub const DEMO_PASSWORD: &str = "Demo-Password-2026";

#[seeder]
pub async fn demo() -> laravel::Result<()> {
    if laravel::config().app.env.is_production() {
        return Err(laravel::Error::msg("the demo seeder never runs in production"));
    }

    if User::first_where(User::email.eq("demo-admin@example.test"))
        .await?
        .is_some()
    {
        return Ok(());
    }

    super::database().await?;
    fill().await
}

/// The demo accounts and content, also the start of the showcase's (`showcase` seeder).
pub(super) async fn fill() -> laravel::Result<()> {
    create!(Role {
        key: "writer",
        name: "Writer",
        description: "Writes and edits pages; a publisher approves changes to live pages.",
        permissions: r#"["admin.access","pages.view","pages.create","pages.edit","media.manage"]"#,
    })
    .await?;

    account("Ada Admin", "demo-admin@example.test", "admin").await?;
    account("Eddie Editor", "demo-editor@example.test", "editor").await?;
    account("Wren Writer", "demo-writer@example.test", "writer").await?;
    account("Casey Customer", "demo-customer@example.test", "user").await?;

    // The modules' demo content: the pages module's pages, globals and menu links, and others'.
    crate::modules::demo().await
}

async fn account(name: &str, email: &str, role: &str) -> laravel::Result<User> {
    create!(User {
        name,
        email,
        role,
        password: DEMO_PASSWORD,
        email_verified_at: laravel::now(),
    })
    .await
}
