//! Admin → Audit log: who may read it, its filters, and its entries in the viewer's language.

use app::models::{AuditLog, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    laravel::model::create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await
}

#[laravel::test]
async fn audit_3_only_auditors_can_read_the_log(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let admin = admin().await?;

    app.get("/admin/audit").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/audit").acting_as(&admin).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn audit_4_the_log_is_filtered_by_any_kind_of_event_and_by_person(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let other = User::factory().create().await?;
    for (event, actor) in [
        ("redirect.created", admin.id),
        ("webhook.created", other.id),
        ("page.created", admin.id),
    ] {
        create!(AuditLog {
            actor_id: Some(actor),
            event: event,
            description: event,
            properties: Some(json!({ "from": "/old" })),
            created_at: laravel::now(),
        })
        .await?;
    }

    app.get(format!("/admin/audit?actor={}", admin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .contains("kinds", "redirect")
        .contains("kinds", "webhook")
        .has_count("logs.data", 2)
        .equals("filters.actorName", admin.name.clone())
        .equals("logs.data.0.properties.from", "/old");

    Ok(())
}

#[laravel::test]
async fn i18n_8_the_audit_log_reads_in_the_viewers_language(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    create!(AuditLog {
        actor_id: admin.id,
        event: "page.created",
        description: "Created page “About us”",
    })
    .await?;

    app.get("/admin/audit")
        .acting_as(&admin)
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .equals("logs.data.0.description", "ページ「About us」を作成しました");

    app.get("/admin")
        .acting_as(&admin)
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .equals("activity.0.description", "ページ「About us」を作成しました");

    // The stored entry stays in English.
    assert_eq!(
        AuditLog::first_where(AuditLog::event.eq("page.created"))
            .await?
            .unwrap()
            .description,
        "Created page “About us”"
    );

    Ok(())
}
