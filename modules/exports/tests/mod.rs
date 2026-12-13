//! Lists as downloads: the list's own filters and permission, headers in the person's language,
//! a record in the audit log, and only the lists a person may export offered to them.

use app::models::{AuditLog, User};
use app::testing::{staff_with, with_module};
use cms_module_contact::models::ContactMessage;
use cms_module_redirects::models::SiteRedirect;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn submissions() -> laravel::Result<()> {
    let answers = |value: &str| format!(r#"[{{"label":"Party size","value":"{value}"}}]"#);
    create!(ContactMessage::factory() { name: "Signup", email: "ann@example.com", form: Some("Signup".to_owned()), fields: Some(answers("4")) }).await?;
    create!(ContactMessage::factory() { name: "Signup", email: "=cmd@example.com", form: Some("Signup".to_owned()), fields: Some(answers("2")) }).await?;
    create!(ContactMessage::factory() { name: "Bea", email: "bea@example.com" }).await?;
    Ok(())
}

#[laravel::test]
async fn exports_1_a_forms_filtered_submissions_download_in_the_persons_language(
    app: Application,
) -> laravel::Result<()> {
    submissions().await?;
    let editor = staff_with(&["admin.access", "contact.read"]).await?;

    let response = app
        .get("/admin/exports/inbox?form=Signup&format=csv")
        .acting_as(&editor)
        .header("accept-language", "ja")
        .await;
    response.assert_ok().assert_header("content-type", "text/csv");
    let csv = response.text();
    let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').trim_end().split("\r\n").collect();
    assert_eq!(lines.len(), 3, "{csv}");
    assert!(lines[0].starts_with("受信日時,名前,メールアドレス"), "{}", lines[0]);
    assert!(lines[0].ends_with(",Party size"), "the form's own questions as columns: {}", lines[0]);
    assert!(lines.iter().skip(1).all(|line| line.contains("Signup")), "{csv}");
    assert!(csv.contains("'=cmd@example.com"), "formulas stay text: {csv}");

    let today = laravel::now().format("%Y-%m-%d").to_string();
    app.get("/admin/exports/inbox?form=Signup")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_download(&format!("inbox-{today}.xlsx"))
        .assert_header("content-type", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet");

    let entry = AuditLog::query()
        .filter(AuditLog::event.eq("export.downloaded"))
        .first()
        .await?
        .expect("audited");
    assert_eq!(entry.actor_id, Some(editor.id));
    assert!(entry.description.contains("Inbox (2 rows, CSV)"), "{}", entry.description);

    Ok(())
}

#[laravel::test]
async fn exports_2_each_list_needs_its_own_permission(app: Application) -> laravel::Result<()> {
    submissions().await?;
    let moderator = staff_with(&["admin.access", "comments.moderate"]).await?;

    app.get("/admin/exports/inbox").acting_as(&moderator).await.assert_forbidden();
    app.get("/admin/exports/comments").acting_as(&moderator).await.assert_ok();
    app.get("/admin/exports/nothing-here").acting_as(&moderator).await.assert_not_found();
    app.get("/admin/exports/inbox").await.assert_redirect_to("/login");

    // The buttons are offered for what the person may export, and nothing else.
    app.get("/admin/comments")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .satisfies("modules.exports.lists", |lists: Vec<String>| lists == ["comments"]);

    Ok(())
}

#[laravel::test]
async fn exports_3_the_core_and_module_lists_download(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    create!(SiteRedirect { from_path: "/old", to: "/new", status: 301i64, hits: 0i64 }).await?;
    create!(SiteRedirect { from_path: "/gone", to: "/else", status: 301i64, hits: 0i64 }).await?;

    let response = app
        .get("/admin/exports/redirects?search=old&format=csv")
        .acting_as(&admin)
        .await;
    response.assert_ok();
    let csv = response.text();
    assert!(csv.contains("/old,/new") && !csv.contains("/gone"), "{csv}");

    for list in ["audit-log", "comments", "inbox"] {
        app.get(format!("/admin/exports/{list}?format=csv"))
            .acting_as(&admin)
            .await
            .assert_ok();
    }

    Ok(())
}

#[laravel::test(app = exports_off)]
async fn exports_4_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/admin/exports/inbox").acting_as(&admin).await.assert_not_found();
    app.get("/admin/audit")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .missing("modules.exports");

    Ok(())
}

fn exports_off() -> Application {
    with_module("exports", false).create()
}
