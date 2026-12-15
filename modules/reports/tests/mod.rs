//! The reports module: members report what modules let them (comments here), staff resolve it with
//! the subject's own actions, and reporters hear the outcome (docs/features/reports.md).

use app::models::{AuditLog, User};
use app::modules::comments::models::Comment;
#[cfg(module = "notifications")]
use app::modules::notifications::delivery::NoticeEmail;
#[cfg(module = "notifications")]
use app::modules::notifications::models::Notification;
use app::modules::reports::models::Report;
use app::testing::{staff_with, sudo, with_module};
use cms_module_pages::models::Page;
#[cfg(module = "notifications")]
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

async fn manager() -> laravel::Result<User> {
    staff_with(&["admin.access", "reports.manage"]).await
}

/// An approved comment by a member on a live post.
async fn comment_by(author: &User) -> laravel::Result<Comment> {
    let post = Page::factory().published().post().create().await?;
    create!(Comment::factory() { page_id: post.id, user_id: Some(author.id), name: "Ada", body: "Buy cheap watches" }).await
}

fn report_of(comment: &Comment, reason: &str) -> serde_json::Value {
    json!({ "module": "comments", "kind": "comment", "subject_id": comment.id, "reason": reason, "note": "Not the first time" })
}

async fn report(app: &Application, by: &User, comment: &Comment, reason: &str) -> TestResponse {
    app.post("/reports").acting_as(by).json(report_of(comment, reason)).await
}

#[laravel::test]
async fn reports_1_members_report_what_they_see_once(app: Application) -> laravel::Result<()> {
    let comment = comment_by(&User::factory().create().await?).await?;
    let member = User::factory().create().await?;

    report(&app, &member, &comment, "spam")
        .await
        .assert_redirect();
    // The note is optional; the form sends it empty.
    let other = User::factory().create().await?;
    app.post("/reports")
        .acting_as(&other)
        .json(json!({ "module": "comments", "kind": "comment", "subject_id": comment.id, "reason": "other", "note": "" }))
        .await
        .assert_redirect();
    // Again: it looks the same and changes nothing (REPORT-2).
    report(&app, &member, &comment, "abuse").await.assert_redirect();

    let reports = Report::query().filter(Report::reporter_id.eq(member.id)).get().await?;
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].reason, "spam");
    assert_eq!(reports[0].note, "Not the first time");
    assert_eq!(reports[0].status, "open");

    // Staff viewing the site as a member can't report in their name.
    let third = User::factory().create().await?;
    app.post("/reports")
        .acting_as(&third)
        .with_session(json!({ "impersonator": 1 }))
        .json(json!({ "module": "comments", "kind": "comment", "subject_id": comment.id, "reason": "spam", "note": "" }))
        .await
        .assert_forbidden();
    assert_eq!(Report::query().filter(Report::reporter_id.eq(third.id)).count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn reports_2_only_members_who_can_see_it_may_report(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let comment = comment_by(&author).await?;
    let member = User::factory().create().await?;

    app.post("/reports").json(report_of(&comment, "spam")).await.assert_unauthorized();
    let unconfirmed = User::factory().unverified().create().await?;
    report(&app, &unconfirmed, &comment, "spam").await.assert_forbidden();

    let waiting = create!(Comment::factory() { page_id: comment.page_id, status: "pending" }).await?;
    report(&app, &member, &waiting, "spam").await.assert_not_found();
    let draft = Page::factory().post().create().await?;
    let on_draft = create!(Comment::factory() { page_id: draft.id }).await?;
    report(&app, &member, &on_draft, "spam").await.assert_not_found();
    app.post("/reports")
        .acting_as(&member)
        .json(json!({ "module": "comments", "kind": "post", "subject_id": comment.id, "reason": "spam" }))
        .await
        .assert_not_found();

    report(&app, &author, &comment, "spam").await.assert_invalid(&["subject_id"]);
    report(&app, &member, &comment, "boring").await.assert_invalid(&["reason"]);
    app.post("/reports")
        .acting_as(&member)
        .json(json!({ "module": "comments", "kind": "comment", "subject_id": comment.id, "reason": "other", "note": "x".repeat(1001) }))
        .await
        .assert_invalid(&["note"]);

    assert_eq!(Report::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn reports_3_reporting_is_rate_limited(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let member = User::factory().create().await?;
    for _ in 0..10 {
        let comment = comment_by(&author).await?;
        report(&app, &member, &comment, "spam").await.assert_redirect();
    }
    let comment = comment_by(&author).await?;
    report(&app, &member, &comment, "spam").await.assert_status(429);

    Ok(())
}

#[laravel::test]
async fn reports_4_staff_see_each_subject_once_without_who_reported(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let comment = comment_by(&User::factory().create().await?).await?;
    let first = create!(User::factory() { email: "first@example.com" }).await?;
    let second = User::factory().create().await?;
    report(&app, &first, &comment, "spam").await.assert_redirect();
    report(&app, &second, &comment, "abuse").await.assert_redirect();

    // Staff hear of it once while it waits.
    #[cfg(module = "notifications")]
    {
        let told = Notification::query().filter(Notification::user_id.eq(manager.id)).get().await?;
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].view("en").text, "New report: Comment by Ada on “".to_owned() + &Page::find(comment.page_id).await?.unwrap().title + "”");
    }

    let editor = User::factory().editor().with_two_factor().create().await?;
    app.get("/admin/reports").acting_as(&editor).await.assert_forbidden();

    let screen = app.get("/admin/reports").acting_as(&manager).await;
    let page = screen.assert_inertia();
    page.component("admin/reports/Index");
    let subjects = page.prop("subjects").expect("subjects");
    assert_eq!(subjects.as_array().map(Vec::len), Some(1), "{subjects}");
    let subject = &subjects[0];
    assert_eq!(subject["count"], 2);
    assert_eq!(subject["reasons"], json!({ "abuse": 1, "spam": 1 }));
    assert_eq!(subject["excerpt"], "Buy cheap watches");
    assert_eq!(subject["kindTitle"], "Comment");
    // On the public site, whichever address staff use.
    let url = subject["url"].as_str().expect("a link");
    assert!(url.starts_with(&app::support::seo::site_base()) && url.ends_with(&format!("#comment-{}", comment.id)), "{url}");
    assert_eq!(subject["key"], format!("comments.comment.{}", comment.id));
    let actions: Vec<&str> = subject["actions"].as_array().unwrap().iter().map(|action| action["key"].as_str().unwrap()).collect();
    assert_eq!(actions, ["hide", "remove"]);
    assert!(!subjects.to_string().contains("first@example.com"), "{subjects}");

    Ok(())
}

#[laravel::test]
async fn reports_5_resolving_acts_and_tells_every_reporter(app: Application) -> laravel::Result<()> {
    #[cfg(module = "notifications")]
    let mail = mail::fake();
    let comment = comment_by(&User::factory().create().await?).await?;
    let first = User::factory().create().await?;
    let second = User::factory().create().await?;
    report(&app, &first, &comment, "spam").await.assert_redirect();
    report(&app, &second, &comment, "spam").await.assert_redirect();
    let manager = manager().await?;

    app.put(format!("/admin/reports/comments.comment.{}", comment.id))
        .acting_as(&manager)
        .json(json!({ "action": "launch" }))
        .await
        .assert_invalid(&["action"]);
    app.put(format!("/admin/reports/comments.comment.{}", comment.id))
        .acting_as(&manager)
        .json(json!({ "action": "hide" }))
        .await
        .assert_redirect();

    assert_eq!(Comment::find(comment.id).await?.unwrap().status, "spam");
    for report in Report::query().get().await? {
        assert_eq!(report.status, "resolved");
        assert_eq!(report.resolution.as_deref(), Some("hide"));
        assert_eq!(report.resolved_by, Some(manager.id));
    }
    #[cfg(module = "notifications")]
    for reporter in [&first, &second] {
        mail.assert_queued_where::<NoticeEmail>(|queued| {
            queued.has_to(&reporter.email) && queued.mailable().text == "Staff took action on what you reported."
        });
    }
    let entry = AuditLog::query().filter(AuditLog::event.eq("report.resolved")).first().await?.expect("audited");
    assert_eq!(entry.actor_id, Some(manager.id));

    // Nothing open is left to resolve.
    app.put(format!("/admin/reports/comments.comment.{}", comment.id))
        .acting_as(&manager)
        .json(json!({ "action": "none" }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn reports_6_staff_may_remove_it_or_leave_it(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let member = User::factory().create().await?;
    let manager = manager().await?;
    let kept = comment_by(&author).await?;
    let removed = comment_by(&author).await?;
    report(&app, &member, &kept, "other").await.assert_redirect();
    report(&app, &member, &removed, "spam").await.assert_redirect();

    app.put(format!("/admin/reports/comments.comment.{}", kept.id))
        .acting_as(&manager)
        .json(json!({ "action": "none" }))
        .await;
    app.put(format!("/admin/reports/comments.comment.{}", removed.id))
        .acting_as(&manager)
        .json(json!({ "action": "remove" }))
        .await
        .assert_redirect();

    assert_eq!(Comment::find(kept.id).await?.unwrap().status, "approved");
    assert!(Comment::find(removed.id).await?.is_none());

    // Resolved subjects stay listed under Resolved, though the comment is gone.
    let screen = app.get("/admin/reports?status=resolved").acting_as(&manager).await;
    let page = screen.assert_inertia();
    let subjects = page.prop("subjects").expect("subjects");
    assert_eq!(subjects.as_array().map(Vec::len), Some(2));
    let mut resolutions: Vec<&str> = subjects.as_array().unwrap().iter().map(|subject| subject["resolution"].as_str().unwrap()).collect();
    resolutions.sort_unstable();
    assert_eq!(resolutions, ["Delete it", "Left as it was"]);

    Ok(())
}

#[laravel::test]
async fn reports_7_suspending_the_author_asks_for_the_password_and_spares_staff(app: Application) -> laravel::Result<()> {
    let author = User::factory().create().await?;
    let comment = comment_by(&author).await?;
    let member = User::factory().create().await?;
    report(&app, &member, &comment, "abuse").await.assert_redirect();
    let suspension = format!("/admin/reports/comments.comment.{}/suspension", comment.id);

    let manager = manager().await?;
    let screen = app.get("/admin/reports").acting_as(&manager).await;
    let page = screen.assert_inertia();
    assert!(!page.prop("subjects").unwrap().to_string().contains("\"suspend\""));
    app.post(&suspension).acting_as(&manager).with_session(sudo()).await.assert_forbidden();

    let admin = User::factory().admin().with_two_factor().create().await?;
    app.put(format!("/admin/reports/comments.comment.{}", comment.id))
        .acting_as(&admin)
        .json(json!({ "action": "suspend" }))
        .await
        .assert_invalid(&["action"]);
    app.post(&suspension).acting_as(&admin).await.assert_redirect_to("/confirm-password");
    assert!(!User::find(author.id).await?.unwrap().is_suspended());

    app.post(&suspension).acting_as(&admin).with_session(sudo()).await.assert_redirect();
    assert!(User::find(author.id).await?.unwrap().is_suspended());
    assert_eq!(Comment::find(comment.id).await?.unwrap().status, "spam");
    assert_eq!(Report::query().first().await?.unwrap().resolution.as_deref(), Some("suspend"));

    // A comment by staff: their account isn't suspended from here.
    let editor = User::factory().editor().with_two_factor().create().await?;
    let theirs = comment_by(&editor).await?;
    report(&app, &member, &theirs, "abuse").await.assert_redirect();
    app.post(format!("/admin/reports/comments.comment.{}/suspension", theirs.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({}))
        .await
        .assert_invalid(&["action"]);
    assert!(!User::find(editor.id).await?.unwrap().is_suspended());

    // Nor is staff of another site, who is a member here: an account is the same everywhere.
    let shop = create!(app::models::Site { key: "elsewhere", name: "Elsewhere", hosts: r#"["elsewhere.test"]"# }).await?;
    let elsewhere = User::factory().create().await?;
    create!(app::models::SiteRole { site_id: shop.id, user_id: elsewhere.id, role: "editor" }).await?;
    let theirs = comment_by(&elsewhere).await?;
    report(&app, &member, &theirs, "abuse").await.assert_redirect();
    app.post(format!("/admin/reports/comments.comment.{}/suspension", theirs.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({}))
        .await
        .assert_invalid(&["action"]);
    assert!(!User::find(elsewhere.id).await?.unwrap().is_suspended());

    Ok(())
}

#[laravel::test]
async fn reports_8_each_site_has_its_own_queue(app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    let comment = comment_by(&User::factory().create().await?).await?;
    report(&app, &User::factory().create().await?, &comment, "spam").await.assert_redirect();

    let admin = User::factory().admin().with_two_factor().create().await?;
    let screen = app.get("/admin/reports").acting_as(&admin).with_session(json!({ "admin_site": shop.id })).await;
    let page = screen.assert_inertia();
    assert_eq!(page.prop("subjects").expect("subjects"), &json!([]));
    app.put(format!("/admin/reports/comments.comment.{}", comment.id))
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(json!({ "action": "none" }))
        .await
        .assert_not_found();

    Ok(())
}

fn reports_off() -> Application {
    with_module("reports", false).create()
}

#[laravel::test(app = reports_off)]
async fn reports_9_switched_off_nothing_is_reported(app: Application) -> laravel::Result<()> {
    let comment = comment_by(&User::factory().create().await?).await?;
    let member = User::factory().create().await?;

    report(&app, &member, &comment, "spam").await.assert_not_found();
    let admin = User::factory().admin().with_two_factor().create().await?;
    app.get("/admin/reports").acting_as(&admin).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn reports_10_reporters_get_their_reports_and_take_them_with_them(app: Application) -> laravel::Result<()> {
    let comment = comment_by(&User::factory().create().await?).await?;
    let member = User::factory().create().await?;
    report(&app, &member, &comment, "private").await.assert_redirect();

    let data = app::modules::personal_data(&member).await?;
    assert_eq!(data["reports"][0]["reason"], "private", "{data:?}");

    app::modules::forget(&member).await?;
    assert_eq!(Report::query().count().await?, 0);

    Ok(())
}

/// Assistants read the queue and resolve it through the same checks as the screen.
#[laravel::test]
async fn reports_11_assistants_list_and_resolve_with_the_permission(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let comment = comment_by(&User::factory().create().await?).await?;
    report(&app, &User::factory().create().await?, &comment, "spam").await.assert_redirect();

    let staff = staff_with(&["admin.access"]).await?;
    assert!(app::tools::call(&staff, &config, false, "reports_list", json!({})).await.is_err());

    let manager = manager().await?;
    let read = app::tools::call(&manager, &config, false, "reports_list", json!({})).await.unwrap();
    let key = read["subjects"][0]["key"].as_str().expect("a subject").to_owned();
    assert!(app::tools::call(&manager, &config, false, "reports_resolve", json!({ "subject": key, "action": "hide" })).await.is_err());

    assert!(app::tools::call(&manager, &config, true, "reports_resolve", json!({ "subject": key, "action": "suspend" })).await.is_err());
    let done = app::tools::call(&manager, &config, true, "reports_resolve", json!({ "subject": key, "action": "hide" }))
        .await
        .unwrap();
    assert_eq!(done["done"], "Reports resolved.");
    assert_eq!(Comment::find(comment.id).await?.unwrap().status, "spam");

    Ok(())
}
