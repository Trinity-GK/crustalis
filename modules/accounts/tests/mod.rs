//! The accounts module: signing up, password resets, the person's own settings and data, the user
//! and role screens, two-factor resets, site roles and impersonation.

mod data;
mod impersonation;
mod password_resets;
mod permissions;
mod registration;
mod settings;
mod users;

use app::models::User;
use app::testing::{staff_with, sudo};
use laravel::testing::prelude::*;

fn switched_off() -> Application {
    app::testing::configure().with_env("ACCOUNTS_ENABLED", "false").create()
}

/// ACCOUNTS-1: installed, the module is on: there's no switch to turn its screens off.
#[laravel::test(app = switched_off)]
async fn accounts_1_the_module_has_no_switch(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/users").acting_as(&admin).await.assert_ok();
    app.get("/admin/roles").acting_as(&admin).await.assert_ok();
    app.get("/admin/users/create")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_ok();

    Ok(())
}

/// ACCOUNTS-2: the overview counts people, and links to the user and role screens only for those
/// who manage them.
#[laravel::test]
async fn accounts_2_the_overview_counts_people_and_links_to_who_manages_them(_app: Application) -> laravel::Result<()> {
    User::factory().create().await?;
    let manager = staff_with(&["admin.access", "users.manage", "roles.manage"]).await?;
    let viewer = staff_with(&["admin.access"]).await?;

    let tiles = app::modules::overview_tiles(&manager).await?;
    let users = tiles.iter().find(|tile| tile.label == "Users").expect("a Users tile");
    assert_eq!(users.value, 3);
    assert_eq!(users.to.as_deref(), Some("/admin/users"));

    let tiles = app::modules::overview_tiles(&viewer).await?;
    let users = tiles.iter().find(|tile| tile.label == "Users").expect("a Users tile");
    assert_eq!(users.to, None);

    assert_eq!(
        app::modules::activity_link("user", 7, &manager).await?.as_deref(),
        Some("/admin/users/7/edit")
    );
    assert_eq!(
        app::modules::activity_link("role", 3, &manager).await?.as_deref(),
        Some("/admin/roles/3/edit")
    );
    assert_eq!(app::modules::activity_link("user", 7, &viewer).await?, None);
    assert_eq!(app::modules::activity_link("role", 3, &viewer).await?, None);

    Ok(())
}

/// ACCOUNTS-3: with the module installed, the pages say so (`accountPages`), so the kernel's
/// layouts link to the profile, the password reset and sign-up.
#[laravel::test]
async fn accounts_3_the_pages_know_the_account_pages_are_here(app: Application) -> laravel::Result<()> {
    app.get("/login")
        .await
        .assert_inertia()
        .equals("accountPages", true)
        .equals("canRegister", true);

    let user = User::factory().create().await?;
    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("accountPages", true);

    Ok(())
}
