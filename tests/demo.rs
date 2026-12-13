use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_demo_seeder_sets_up_every_screen_once(_app: Application) -> laravel::Result<()> {
    app::seeders::demo().await?;
    app::seeders::demo().await?;

    for email in [
        "demo-admin@example.test",
        "demo-editor@example.test",
        "demo-writer@example.test",
    ] {
        assert!(User::first_where(User::email.eq(email)).await?.is_some(), "{email}");
    }
    assert_eq!(User::query().count().await?, 4, "running it twice adds nothing");
    // The modules' demo content has its own tests (the pages module's `seeding`).

    Ok(())
}
