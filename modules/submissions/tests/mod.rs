//! The submissions module: members post entries of the types staff open, which go live or wait for
//! review (docs/features/submissions.md, SUBMIT-1 to SUBMIT-8).

use app::models::{AuditLog, User};
use app::modules::media::models::Media;
#[cfg(module = "notifications")]
use app::modules::notifications::delivery::NoticeEmail;
use app::modules::submissions::decisions;
use app::modules::submissions::models::{State, Submission, SubmissionPicture, SubmissionType};
use app::testing::{staff_with, with_module};
use cms_module_pages::models::{Page, PageStatus};
use laravel::http::client::Attachment;
#[cfg(module = "notifications")]
use laravel::mail;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

/// Staff who review entries and may publish posts.
async fn reviewer() -> laravel::Result<User> {
    staff_with(&[
        "admin.access",
        "submissions.manage",
        "posts.view",
        "posts.create",
        "posts.edit",
        "posts.publish",
    ])
    .await
}

/// Opens blog posts to members, reviewed or not.
async fn open_posts(review: bool) -> laravel::Result<SubmissionType> {
    create!(SubmissionType {
        content_type: "post",
        open: true,
        review: review,
        per_day: 5,
        open_limit: 10,
    })
    .await
}

fn entry(title: &str, send: bool) -> serde_json::Value {
    json!({
        "content_type": "post",
        "title": title,
        "summary": "A short summary.",
        "body": "Some **bold** text and a [link](https://example.com).",
        "fields": { "byline": "Mina" },
        "send": send,
    })
}

async fn post(app: &Application, member: &User, body: serde_json::Value) -> TestResponse {
    app.post("/submissions").acting_as(member).json(body).await
}

async fn latest() -> laravel::Result<(Submission, Page)> {
    let submission = Submission::query()
        .order_by(Submission::id.desc())
        .first()
        .await?
        .expect("an entry");
    let page = Page::query().find(submission.page_id).await?.expect("its item");
    Ok((submission, page))
}

async fn upload(app: &Application, member: &User) -> laravel::Result<Media> {
    app.post("/submissions/pictures")
        .acting_as(member)
        .attach("picture", Attachment::fake_image("tomatoes.png", 640, 480))
        .await
        .assert_redirect();
    let picture = SubmissionPicture::query()
        .filter(SubmissionPicture::user_id.eq(member.id))
        .order_by(SubmissionPicture::id.desc())
        .first()
        .await?
        .expect("a picture");
    Ok(Media::query().find(picture.media_id).await?.expect("its file"))
}

/// SUBMIT-1: members post only types staff opened, signed in with a confirmed address, and only
/// ever see their own entries.
#[laravel::test]
async fn submissions_1_members_post_only_open_types_and_see_their_own(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    app.get("/submissions").await.assert_redirect_to("/login");
    let unconfirmed = User::factory().unverified().create().await?;
    app.get("/submissions").acting_as(&unconfirmed).await.assert_redirect();
    app.get("/submissions/create?kind=post").acting_as(&member).await.assert_not_found();
    post(&app, &member, entry("Too early", false)).await.assert_not_found();

    let page = app.get("/submissions").acting_as(&member).await;
    assert_eq!(page.assert_inertia().prop("types"), Some(&json!([])));

    open_posts(true).await?;
    app.get("/submissions/create?kind=post")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("submissions/Form");
    app.get("/submissions/create?kind=page").acting_as(&member).await.assert_not_found();
    post(&app, &member, entry("Balcony herbs", false)).await.assert_redirect();
    let (mine, item) = latest().await?;
    assert_eq!(item.author_id, Some(member.id));
    assert_eq!(item.slug, "balcony-herbs");
    assert_eq!(item.status, PageStatus::Draft);
    assert_eq!(mine.state, State::Draft);

    let list = app.get("/submissions").acting_as(&member).await;
    let list = list.assert_inertia();
    list.component("submissions/Index");
    assert_eq!(list.prop("entries").expect("entries")[0]["title"], "Balcony herbs");
    assert_eq!(list.prop("types").expect("types")[0]["key"], "post");

    let other = User::factory().create().await?;
    let other_list = app.get("/submissions").acting_as(&other).await;
    assert_eq!(other_list.assert_inertia().prop("entries"), Some(&json!([])));
    app.get(format!("/submissions/{}/edit", mine.id)).acting_as(&other).await.assert_not_found();
    app.put(format!("/submissions/{}", mine.id))
        .acting_as(&other)
        .json(entry("Taken over", true))
        .await
        .assert_not_found();
    app.delete(format!("/submissions/{}", mine.id)).acting_as(&other).await.assert_not_found();
    assert!(Page::query().find(item.id).await?.is_some());

    // Closing the type stops new entries and changes to old ones.
    let mut settings = SubmissionType::of("post").await?.expect("saved");
    update!(settings { open: false }).await?;
    app.put(format!("/submissions/{}", mine.id))
        .acting_as(&member)
        .json(entry("Still mine", false))
        .await
        .assert_not_found();

    Ok(())
}

/// SUBMIT-2: staff open a type only when the member form can fill in all its fields; pages never.
#[laravel::test(app = examples_on)]
async fn submissions_2_only_types_members_can_fill_in_open(app: Application) -> laravel::Result<()> {
    let manager = staff_with(&["admin.access", "submissions.manage"]).await?;
    let settings = json!({ "open": true, "review": true, "per_day": 3, "open_limit": 4 });

    let screen = app.get("/admin/submissions/types").acting_as(&manager).await;
    let screen = screen.assert_inertia();
    screen.component("admin/submissions/Types");
    let types = screen.prop("types").expect("types").as_array().expect("a list").clone();
    assert!(!types.iter().any(|kind| kind["key"] == "page"));
    let recipe = types.iter().find(|kind| kind["key"] == "recipe").expect("recipes");
    assert!(recipe["unhandled"].as_array().is_some_and(|labels| !labels.is_empty()), "{recipe}");

    app.put("/admin/submissions/types/recipe")
        .acting_as(&manager)
        .json(settings.clone())
        .await
        .assert_invalid(&["open"]);
    app.put("/admin/submissions/types/page")
        .acting_as(&manager)
        .json(settings.clone())
        .await
        .assert_not_found();
    app.put("/admin/submissions/types/post")
        .acting_as(&manager)
        .json(json!({ "open": true, "review": true, "per_day": 0, "open_limit": 4 }))
        .await
        .assert_invalid(&["per_day"]);
    app.put("/admin/submissions/types/post")
        .acting_as(&manager)
        .json(settings.clone())
        .await
        .assert_redirect();

    // Without review entries go live on their own, which only staff who may publish posts may allow.
    let unreviewed = json!({ "open": true, "review": false, "per_day": 3, "open_limit": 4 });
    app.put("/admin/submissions/types/post")
        .acting_as(&manager)
        .json(unreviewed.clone())
        .await
        .assert_invalid(&["review"]);
    app.put("/admin/submissions/types/post")
        .acting_as(&reviewer().await?)
        .json(unreviewed)
        .await
        .assert_redirect();
    app.put("/admin/submissions/types/post")
        .acting_as(&manager)
        .json(settings)
        .await
        .assert_redirect();

    let saved = SubmissionType::of("post").await?.expect("saved");
    assert!(saved.open && saved.review);
    assert_eq!((saved.per_day, saved.open_limit), (3, 4));
    assert_eq!(AuditLog::query().filter(AuditLog::event.eq("submission_type.updated")).count().await?, 3);

    let editor = staff_with(&["admin.access"]).await?;
    app.get("/admin/submissions/types").acting_as(&editor).await.assert_forbidden();

    Ok(())
}

/// SUBMIT-3: the editor's checks apply, and members' Markdown has no HTML, blocks or pictures that
/// aren't their own.
#[laravel::test]
async fn submissions_3_what_members_write_is_checked(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    open_posts(true).await?;
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    let theirs = upload(&app, &other).await?;
    let mine = upload(&app, &member).await?;

    let with = |body: &str, fields: serde_json::Value| {
        json!({ "content_type": "post", "title": "Herbs", "body": body, "fields": fields, "send": true })
    };
    post(&app, &member, with("Hello <b>there</b>", json!({}))).await.assert_invalid(&["body"]);
    post(&app, &member, with("<img src=x onerror=alert(1)>", json!({}))).await.assert_invalid(&["body"]);
    post(&app, &member, with("```cta\ntitle: Buy now\n```", json!({}))).await.assert_invalid(&["body"]);
    post(&app, &member, with("![Pixel](https://tracker.example/p.gif)", json!({}))).await.assert_invalid(&["body"]);
    let their_picture = format!("![Theirs]({})", theirs.urls().large);
    post(&app, &member, with(&their_picture, json!({}))).await.assert_invalid(&["body"]);
    post(&app, &member, with("Fine.", json!({ "byline": "x".repeat(121) }))).await.assert_invalid(&["fields.byline"]);
    post(&app, &member, with("Fine.", json!({ "secret": "y" }))).await.assert_invalid(&["fields.secret"]);
    post(&app, &member, json!({ "content_type": "post", "title": "", "body": "" })).await.assert_invalid(&["title", "body"]);
    assert_eq!(Submission::query().count().await?, 0);

    let my_picture = format!("Look:\n\n![Mine]({})", mine.urls().large);
    post(&app, &member, with(&my_picture, json!({ "byline": "Mina" }))).await.assert_redirect();
    let (_, item) = latest().await?;
    assert!(item.body.contains(&mine.urls().large));

    Ok(())
}

/// SUBMIT-4: limits per type on entries started a day and on ones not live yet.
#[laravel::test]
async fn submissions_4_members_stay_within_the_limits(app: Application) -> laravel::Result<()> {
    let mut settings = open_posts(true).await?;
    update!(settings { per_day: 2, open_limit: 2 }).await?;
    let member = User::factory().create().await?;

    post(&app, &member, entry("One", false)).await.assert_redirect();
    post(&app, &member, entry("Two", false)).await.assert_redirect();
    post(&app, &member, entry("Three", false)).await.assert_invalid(&["title"]);
    assert_eq!(Submission::query().count().await?, 2);

    // A new day, but still two drafts open.
    update!(settings { per_day: 5 }).await?;
    post(&app, &member, entry("Three", false)).await.assert_invalid(&["title"]);

    // Another member has their own allowance.
    let other = User::factory().create().await?;
    post(&app, &other, entry("Theirs", false)).await.assert_redirect();

    Ok(())
}

/// SUBMIT-4: pictures are images, re-made, counted per member, and deleted only while unused.
#[laravel::test]
async fn submissions_5_pictures_are_members_own(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    open_posts(true).await?;
    let member = User::factory().create().await?;

    app.post("/submissions/pictures")
        .acting_as(&member)
        .attach("picture", Attachment::from_data(b"<svg onload=alert(1)>".to_vec(), "x.svg"))
        .await
        .assert_invalid(&["picture"]);
    let picture = upload(&app, &member).await?;
    assert_eq!(picture.uploaded_by, Some(member.id));
    disk.assert_exists(&picture.path("original")).await;

    let form = app.get("/submissions/create?kind=post").acting_as(&member).await;
    assert_eq!(form.assert_inertia().prop("pictures").expect("pictures")[0]["id"], picture.id);

    // Another member's picture can't be deleted, or used in a field.
    let other = User::factory().create().await?;
    app.delete(format!("/submissions/pictures/{}", picture.id)).acting_as(&other).await.assert_not_found();
    let mut theirs = entry("Borrowed", false);
    theirs["fields"]["byline"] = json!("Them");
    let mut fields_with_media = theirs.clone();
    fields_with_media["body"] = json!(format!("![x]({})", picture.urls().large));
    post(&app, &other, fields_with_media).await.assert_invalid(&["body"]);

    // A picture an entry shows stays until it's taken out.
    post(&app, &member, json!({
        "content_type": "post",
        "title": "Tomatoes",
        "body": format!("![Tomatoes]({})", picture.urls().large),
        "send": false,
    }))
    .await
    .assert_redirect();
    app.delete(format!("/submissions/pictures/{}", picture.id))
        .acting_as(&member)
        .await
        .assert_invalid(&["picture"]);
    let (submission, _) = latest().await?;
    app.put(format!("/submissions/{}", submission.id))
        .acting_as(&member)
        .json(json!({ "title": "Tomatoes", "body": "No picture now.", "send": false }))
        .await
        .assert_redirect();
    app.delete(format!("/submissions/pictures/{}", picture.id))
        .acting_as(&member)
        .await
        .assert_redirect();
    assert!(Media::query().find(picture.id).await?.is_none());
    disk.assert_missing(&picture.path("original")).await;

    // At most so many a day.
    for number in 0..app::modules::submissions::pictures::PER_DAY {
        let media = create!(Media {
            uploaded_by: Some(member.id),
            disk: "public",
            directory: format!("earlier-{number}"),
            original_name: "earlier.png",
            mime: "image/png",
            size: 100,
            width: 10,
            height: 10,
        })
        .await?;
        create!(SubmissionPicture { user_id: member.id, media_id: media.id }).await?;
    }
    app.post("/submissions/pictures")
        .acting_as(&member)
        .attach("picture", Attachment::fake_image("more.png", 64, 64))
        .await
        .assert_invalid(&["picture"]);

    Ok(())
}

/// SUBMIT-4: a member's pictures may take so much space, however few they are.
#[laravel::test]
async fn submissions_14_pictures_have_a_space_limit(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    open_posts(true).await?;
    let member = User::factory().create().await?;
    upload(&app, &member).await?;
    let media = create!(Media {
        uploaded_by: Some(member.id),
        disk: "public",
        directory: "huge",
        original_name: "huge.png",
        mime: "image/png",
        size: app::modules::submissions::pictures::MOST_BYTES,
        width: 10,
        height: 10,
    })
    .await?;
    create!(SubmissionPicture { user_id: member.id, media_id: media.id }).await?;

    app.post("/submissions/pictures")
        .acting_as(&member)
        .attach("picture", Attachment::fake_image("more.png", 64, 64))
        .await
        .assert_invalid(&["picture"]);
    // Another member's space is their own.
    upload(&app, &User::factory().create().await?).await?;

    Ok(())
}

/// SUBMIT-5: sending a reviewed type's entry puts it in the queue and tells staff; other types go
/// live at once; editing a live reviewed entry takes it off the site until it's approved again.
#[laravel::test]
async fn submissions_6_sent_entries_wait_or_go_live(app: Application) -> laravel::Result<()> {
    #[cfg(module = "notifications")]
    let mail = mail::fake();
    let mut settings = open_posts(true).await?;
    #[cfg(module = "notifications")]
    let manager = reviewer().await?;
    let member = User::factory().create().await?;

    post(&app, &member, entry("Balcony herbs", false)).await.assert_redirect();
    let (draft, _) = latest().await?;
    app.put(format!("/submissions/{}", draft.id))
        .acting_as(&member)
        .json(entry("Balcony herbs", true))
        .await
        .assert_redirect();
    let (waiting, item) = latest().await?;
    assert_eq!(waiting.state, State::Waiting);
    assert!(waiting.sent_at.is_some());
    assert_eq!(item.status, PageStatus::Draft);
    app.get("/blog/balcony-herbs").await.assert_not_found();
    #[cfg(module = "notifications")]
    mail.assert_queued_where::<NoticeEmail>(|queued| {
        queued.has_to(&manager.email) && queued.mailable().text.contains("Balcony herbs")
    });

    update!(settings { review: false }).await?;
    post(&app, &member, entry("Window boxes", true)).await.assert_redirect();
    let (live, item) = latest().await?;
    assert_eq!(live.state, State::Live);
    assert!(item.is_live());
    app.get("/blog/window-boxes").await.assert_ok();

    // Back to reviewed: changing the live one takes it off the site, at the same address.
    update!(settings { review: true }).await?;
    app.put(format!("/submissions/{}", live.id))
        .acting_as(&member)
        .json(entry("Window boxes, revised", false))
        .await
        .assert_redirect();
    let (changed, item) = latest().await?;
    assert_eq!(changed.state, State::Waiting);
    assert_eq!(item.slug, "window-boxes");
    assert_eq!(item.title, "Window boxes, revised");
    app.get("/blog/window-boxes").await.assert_not_found();

    // Withdrawing deletes it.
    app.delete(format!("/submissions/{}", changed.id)).acting_as(&member).await.assert_redirect_to("/submissions");
    assert!(Page::query().find(item.id).await?.is_none());
    assert!(Submission::query().find(changed.id).await?.is_none());

    Ok(())
}

/// SUBMIT-6: approving names the version staff reviewed; one its member changed since stays waiting.
#[laravel::test]
async fn submissions_13_approving_needs_the_version_staff_saw(app: Application) -> laravel::Result<()> {
    open_posts(true).await?;
    let member = User::factory().create().await?;
    post(&app, &member, entry("Balcony herbs", true)).await.assert_redirect();
    let (submission, _) = latest().await?;
    let manager = reviewer().await?;
    let shown = app.get(format!("/admin/submissions/{}", submission.id)).acting_as(&manager).await;
    let version = shown.assert_inertia().prop("submission").expect("entry")["version"].as_str().unwrap().to_owned();
    let decide = |body: serde_json::Value| {
        app.post(format!("/admin/submissions/{}/decision", submission.id)).json(body)
    };

    let mut changed = entry("Balcony herbs", true);
    changed["body"] = json!("Buy cheap pills at spam.example");
    app.put(format!("/submissions/{}", submission.id)).acting_as(&member).json(changed).await.assert_redirect();
    decide(json!({ "decision": "approve", "version": version })).acting_as(&manager).await.assert_invalid(&["decision"]);
    decide(json!({ "decision": "approve" })).acting_as(&manager).await.assert_invalid(&["decision"]);
    let (waiting, item) = latest().await?;
    assert_eq!(waiting.state, State::Waiting);
    assert!(!item.is_live());

    let shown = app.get(format!("/admin/submissions/{}", submission.id)).acting_as(&manager).await;
    let fresh = shown.assert_inertia().prop("submission").expect("entry")["version"].as_str().unwrap().to_owned();
    assert_ne!(fresh, version);
    decide(json!({ "decision": "approve", "version": fresh })).acting_as(&manager).await.assert_redirect();
    assert_eq!(latest().await?.0.state, State::Live);

    Ok(())
}

/// SUBMIT-6: a decision acts on the entry as it is when it's taken, not as it was when its request
/// read it: an entry sent back meanwhile (by other staff, or a report) isn't put live.
#[laravel::test]
async fn submissions_16_a_decision_sees_what_changed_since_it_was_read(app: Application) -> laravel::Result<()> {
    open_posts(true).await?;
    let member = User::factory().create().await?;
    post(&app, &member, entry("Balcony herbs", true)).await.assert_redirect();
    let (read, item) = latest().await?;
    let manager = reviewer().await?;
    let version = decisions::version(&item);

    decisions::send_back(&manager, read.clone(), "Add a photo.").await?;
    let approved = decisions::approve(&manager, read, &version).await;

    assert!(approved.is_err(), "an entry sent back meanwhile can't be approved");
    let (decided, item) = latest().await?;
    assert_eq!(decided.state, State::Returned);
    assert!(!item.is_live());

    Ok(())
}

/// SUBMIT-6: staff approve waiting entries (with permission to publish the type) or send them back
/// with a reason; the member is told and each decision is audited.
#[laravel::test]
async fn submissions_7_staff_approve_or_send_back(app: Application) -> laravel::Result<()> {
    #[cfg(module = "notifications")]
    let mail = mail::fake();
    open_posts(true).await?;
    let member = User::factory().create().await?;
    post(&app, &member, entry("Balcony herbs", true)).await.assert_redirect();
    let (submission, _) = latest().await?;
    let manager = reviewer().await?;
    let moderator = staff_with(&["admin.access", "submissions.manage"]).await?;
    let editor = staff_with(&["admin.access", "posts.publish"]).await?;

    let queue = app.get("/admin/submissions").acting_as(&manager).await;
    let queue = queue.assert_inertia();
    queue.component("admin/submissions/Index");
    assert_eq!(queue.prop("submissions").expect("rows")["data"][0]["title"], "Balcony herbs");
    assert_eq!(queue.prop("waiting"), Some(&json!(1)));
    let shown = app.get(format!("/admin/submissions/{}", submission.id)).acting_as(&manager).await;
    let shown = shown.assert_inertia();
    shown.component("admin/submissions/Show");
    assert!(shown.prop("submission").expect("entry")["body"].as_str().unwrap().contains("<strong>bold</strong>"));
    app.get("/admin/submissions").acting_as(&editor).await.assert_forbidden();

    let decide = |body: serde_json::Value| {
        app.post(format!("/admin/submissions/{}/decision", submission.id)).json(body)
    };
    let version = shown.prop("submission").expect("entry")["version"].as_str().unwrap().to_owned();
    decide(json!({ "decision": "approve", "version": version })).acting_as(&moderator).await.assert_forbidden();
    decide(json!({ "decision": "return" })).acting_as(&manager).await.assert_invalid(&["reason"]);
    decide(json!({ "decision": "return", "reason": "Add where the herbs came from." }))
        .acting_as(&manager)
        .await
        .assert_redirect();
    let (returned, item) = latest().await?;
    assert_eq!(returned.state, State::Returned);
    assert_eq!(returned.reason.as_deref(), Some("Add where the herbs came from."));
    assert_eq!(item.status, PageStatus::Draft);
    #[cfg(module = "notifications")]
    mail.assert_queued_where::<NoticeEmail>(|queued| {
        queued.has_to(&member.email) && queued.mailable().text.contains("Add where the herbs came from.")
    });
    let mine = app.get(format!("/submissions/{}/edit", returned.id)).acting_as(&member).await;
    assert_eq!(mine.assert_inertia().prop("entry").expect("entry")["reason"], "Add where the herbs came from.");
    decide(json!({ "decision": "approve" })).acting_as(&manager).await.assert_invalid(&["decision"]);

    app.put(format!("/submissions/{}", returned.id))
        .acting_as(&member)
        .json(entry("Balcony herbs", true))
        .await
        .assert_redirect();
    // What staff approve is what they looked at: an entry changed since is refused.
    decide(json!({ "decision": "approve", "version": version })).acting_as(&manager).await.assert_redirect();
    let (live, item) = latest().await?;
    assert_eq!(live.state, State::Live);
    assert_eq!(live.decided_by, Some(manager.id));
    assert!(live.reason.is_none());
    assert!(item.is_live());
    app.get("/blog/balcony-herbs").await.assert_ok();
    #[cfg(module = "notifications")]
    mail.assert_queued_where::<NoticeEmail>(|queued| {
        queued.has_to(&member.email) && queued.mailable().text.contains("approved")
    });

    let events: Vec<String> = AuditLog::query()
        .filter(AuditLog::event.like("submission.%"))
        .order_by(AuditLog::id)
        .get()
        .await?
        .into_iter()
        .map(|entry| entry.event)
        .collect();
    assert_eq!(events, ["submission.returned", "submission.approved"]);

    Ok(())
}

/// SUBMIT-7: readers report a live entry, and "Take it down" takes it off the site for review.
#[laravel::test]
async fn submissions_8_reported_entries_are_taken_down(app: Application) -> laravel::Result<()> {
    open_posts(false).await?;
    let member = User::factory().create().await?;
    post(&app, &member, entry("Window boxes", true)).await.assert_redirect();
    let (submission, _) = latest().await?;

    let page = app.get("/blog/window-boxes").await;
    let page = page.assert_inertia();
    assert_eq!(page.prop("sections").expect("sections")["submissions"]["id"], submission.id);

    let reporter = User::factory().create().await?;
    let report = json!({ "module": "submissions", "kind": "entry", "subject_id": submission.id, "reason": "spam", "note": "" });
    app.post("/reports").acting_as(&reporter).json(report.clone()).await.assert_redirect();

    let staff = staff_with(&["admin.access", "reports.manage"]).await?;
    app.put(format!("/admin/reports/submissions.entry.{}", submission.id))
        .acting_as(&staff)
        .json(json!({ "action": "hide" }))
        .await
        .assert_redirect();
    app.get("/blog/window-boxes").await.assert_not_found();
    let (taken, _) = latest().await?;
    assert_eq!(taken.state, State::Returned);
    assert!(taken.reason.is_some());
    assert_eq!(AuditLog::query().filter(AuditLog::event.eq("submission.taken_down")).count().await?, 1);

    // Off the site, it can't be reported; sent again, it waits for review even though posts don't.
    let other = User::factory().create().await?;
    app.post("/reports").acting_as(&other).json(report).await.assert_not_found();
    app.put(format!("/submissions/{}", taken.id))
        .acting_as(&member)
        .json(entry("Window boxes", true))
        .await
        .assert_redirect();
    let (again, _) = latest().await?;
    assert_eq!(again.state, State::Waiting, "back for review, though posts don't need it here");

    Ok(())
}

/// SUBMIT-8: the data export has a member's entries and pictures; forgetting them deletes both.
#[laravel::test]
async fn submissions_9_entries_go_with_their_member(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    open_posts(true).await?;
    let member = User::factory().create().await?;
    let picture = upload(&app, &member).await?;
    post(&app, &member, entry("Balcony herbs", true)).await.assert_redirect();
    let (_, item) = latest().await?;

    let data = app::modules::personal_data(&member).await?;
    assert_eq!(data["submissions"]["entries"][0]["title"], "Balcony herbs", "{data:?}");
    assert_eq!(data["submissions"]["entries"][0]["state"], "waiting");
    assert_eq!(data["submissions"]["pictures"].as_array().map(Vec::len), Some(1));

    app::modules::forget(&member).await?;
    assert!(Page::query().find(item.id).await?.is_none());
    assert_eq!(Submission::query().count().await?, 0);
    assert!(Media::query().find(picture.id).await?.is_none());
    disk.assert_missing(&picture.path("original")).await;

    Ok(())
}

/// A member's live entries are on their public profile; staff publishing one in the content editor
/// counts as approving it.
#[laravel::test]
async fn submissions_10_live_entries_show_on_the_profile(app: Application) -> laravel::Result<()> {
    open_posts(true).await?;
    let member = User::factory().create().await?;
    app.put("/settings/public-profile")
        .acting_as(&member)
        .json(json!({ "handle": "mina", "display_name": "Mina", "public": true }))
        .await
        .assert_redirect();
    post(&app, &member, entry("Balcony herbs", true)).await.assert_redirect();

    let sections = |response: &TestResponse| {
        response
            .assert_inertia()
            .prop("sections")
            .and_then(|sections| sections.as_array().cloned())
            .unwrap_or_default()
            .into_iter()
            .find(|section| section["module"] == "submissions")
    };
    assert!(sections(&app.get("/people/mina").await).is_none(), "nothing live yet");

    let (submission, mut item) = latest().await?;
    update!(item { status: PageStatus::Published, published_at: laravel::now() }).await?;
    let followed = Submission::query().find(submission.id).await?.expect("kept");
    assert_eq!(followed.state, State::Live);

    let shown = sections(&app.get("/people/mina").await).expect("a section");
    assert_eq!(shown["items"][0]["title"], "Balcony herbs", "{shown}");

    Ok(())
}

/// Assistants list and decide on entries through the same checks as the screen.
#[laravel::test]
async fn submissions_11_assistants_list_and_decide(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    open_posts(true).await?;
    let member = User::factory().create().await?;
    post(&app, &member, entry("Balcony herbs", true)).await.assert_redirect();
    let (submission, _) = latest().await?;

    let staff = staff_with(&["admin.access"]).await?;
    assert!(app::tools::call(&staff, &config, false, "submissions_list", json!({})).await.is_err());

    let manager = reviewer().await?;
    let listed = app::tools::call(&manager, &config, false, "submissions_list", json!({})).await.expect("listed");
    assert_eq!(listed["entries"][0]["id"], submission.id, "{listed}");
    let version = listed["entries"][0]["version"].as_str().expect("a version").to_owned();
    let stale = json!({ "id": submission.id, "decision": "approve", "version": "0" });
    assert!(app::tools::call(&manager, &config, true, "submissions_decide", stale).await.is_err(), "a version it wasn't given");
    let decision = json!({ "id": submission.id, "decision": "approve", "version": version });
    assert!(app::tools::call(&manager, &config, false, "submissions_decide", decision.clone()).await.is_err(), "a read-only connection");
    app::tools::call(&manager, &config, true, "submissions_decide", decision).await.expect("approved");
    app.get("/blog/balcony-herbs").await.assert_ok();

    Ok(())
}

#[laravel::test(app = submissions_off)]
async fn submissions_12_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    app.get("/submissions").acting_as(&member).await.assert_not_found();
    let admin = User::factory().admin().with_two_factor().create().await?;
    app.get("/admin/submissions").acting_as(&admin).await.assert_not_found();
    Ok(())
}

fn submissions_off() -> Application {
    with_module("submissions", false).create()
}

fn examples_on() -> Application {
    with_module("examples", true).create()
}

/// SUBMIT-7: suspending a member takes their live entries off the site, sent back to them.
#[laravel::test]
async fn submissions_15_a_suspended_members_entries_leave_the_site(app: Application) -> laravel::Result<()> {
    open_posts(false).await?;
    let member = User::factory().create().await?;
    post(&app, &member, entry("Window boxes", true)).await.assert_redirect();
    app.get("/blog/window-boxes").await.assert_ok();

    let mut suspended = member.fresh().await?.expect("the member");
    update!(suspended { suspended_at: Some(laravel::now().timestamp()) }).await?;

    app.get("/blog/window-boxes").await.assert_not_found();
    let (entry, item) = latest().await?;
    assert_eq!(entry.state, State::Returned);
    assert!(entry.reason.is_some());
    assert_eq!(item.status, PageStatus::Draft);

    Ok(())
}
