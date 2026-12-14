use app::models::{AuditLog, User};
use cms_module_pages::models::Page;
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

#[cfg(module = "accounts")]
#[laravel::test]
async fn role_3_editors_manage_pages_but_not_users(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let other = User::factory().create().await?;

    app.get("/admin/pages").acting_as(&editor).await.assert_ok();
    app.get("/admin/users").acting_as(&editor).await.assert_forbidden();

    app.post("/admin/users")
        .acting_as(&editor)
        .form([
            ("name", "Sneaky"),
            ("email", "sneaky@example.com"),
            ("role", "admin"),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
        ])
        .await
        .assert_forbidden();

    app.delete(format!("/admin/users/{}", other.id))
        .acting_as(&editor)
        .await
        .assert_forbidden();

    app.assert_database_missing("users", json!({ "email": "sneaky@example.com" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn admin_3_overview_activity_links_to_what_it_is_about(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let post = create!(Page::factory().post() { title: "News", slug: "news" }).await?;
    let gone = create!(Page::factory() { slug: "gone", deleted_at: Some(laravel::now()) }).await?;
    let about = |event: &'static str, id: u64| {
        create!(AuditLog {
            event: event,
            description: event,
            subject_type: Some("page"),
            subject_id: Some(id as i64),
            created_at: laravel::now(),
        })
    };
    let about_post = about("entry.created", post.id).await?;
    let about_gone = about("page.trashed", gone.id).await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals(
            &format!("activityLinks.{}", about_post.id),
            format!("/admin/content/post/{}/edit", post.id),
        )
        .missing(&format!("activityLinks.{}", about_gone.id));

    Ok(())
}
