//! The comments module: posting, moderation, spam checks, settings and permissions.

use app::models::User;
use cms_module_pages::models::Page;
use app::modules::comments::CommentPublished;
use app::modules::comments::mail::NewCommentEmail;
use app::modules::comments::models::Comment;
use app::support::honeypot;
use app::testing::{set_module_setting, staff_with, sudo, with_module};
use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::{broadcast, mail};

/// A token issued long enough ago to pass the honeypot's timing check.
fn form_token() -> String {
    let issued = laravel::now().timestamp().as_second() - 10;
    laravel::crypt::encrypt_string(&issued.to_string()).unwrap()
}

async fn post() -> laravel::Result<Page> {
    Page::factory().published().post().create().await
}

fn guest_comment(page: &Page, body: &str) -> serde_json::Value {
    json!({
        "page_id": page.id,
        "name": "Ada",
        "email": "Ada@Example.com",
        "body": body,
        "form_token": form_token(),
    })
}

async fn moderator() -> laravel::Result<User> {
    staff_with(&["admin.access", "comments.moderate"]).await
}

#[laravel::test]
async fn comments_1_guests_comment_and_moderators_hear_about_it(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let moderator = moderator().await?;
    let post = post().await?;

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .equals("sections.comments.pageId", post.id)
        .equals("sections.comments.guests", true)
        .has("sections.comments.honeypot.token");

    app.post("/comments")
        .json(guest_comment(&post, "Nice *post*, see [this](https://example.com)."))
        .await
        .assert_redirect();

    let comment = Comment::query().first().await?.expect("it was kept");
    assert_eq!(
        (comment.status.as_str(), comment.email.as_str()),
        ("pending", "ada@example.com")
    );
    mail.assert_queued_where::<NewCommentEmail>(|queued| {
        queued.has_to(&moderator.email) && queued.mailable().pending && queued.mailable().html.contains("<em>post</em>")
    });

    // Not shown until a moderator approves it.
    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .equals("sections.comments.comments", json!([]));

    Ok(())
}

#[laravel::test]
async fn comments_2_moderators_approve_and_it_goes_live(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let moderator = moderator().await?;
    let post = post().await?;
    let comment =
        create!(Comment::factory() { page_id: post.id, status: "pending", body: "Hello [x](https://e.com)" }).await?;

    app.get("/admin/comments")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .component("admin/comments/Index")
        .equals("comments.data.0.id", comment.id)
        .equals("counts.pending", 1);

    app.put(format!("/admin/comments/{}", comment.id))
        .acting_as(&moderator)
        .json(json!({ "status": "approved" }))
        .await
        .assert_redirect();

    let approved = Comment::find_or_fail(comment.id).await?;
    assert!(approved.approved_at.is_some());
    broadcasts.assert_broadcasted_where::<CommentPublished>(|event| {
        event.channels == [format!("comments.{}", post.id)] && event.payload["comment"]["id"] == comment.id
    });
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "comment.approved", "subject_id": comment.id }),
    )
    .await;

    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .equals("sections.comments.comments.0.id", comment.id)
        .satisfies("sections.comments.comments.0.html", |html: String| {
            html.contains(r#"rel="nofollow ugc noopener noreferrer""#)
        })
        .missing("sections.comments.comments.0.email");

    app.delete(format!("/admin/comments/{}", comment.id))
        .acting_as(&moderator)
        .await
        .assert_redirect();
    assert_eq!(Comment::query().count().await?, 0);
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "comment.deleted", "subject_id": comment.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn comments_3_returning_commenters_are_approved_and_spammers_stay_spam(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let mail = mail::fake();
    let post = post().await?;
    let ada = User::factory().create().await?;
    create!(Comment::factory() { page_id: post.id, user_id: Some(ada.id), email: "ada@example.com" }).await?;
    create!(Comment::factory() { page_id: post.id, email: "spam@example.com", status: "spam" }).await?;

    let mut signed_in = guest_comment(&post, "Me again!");
    signed_in.as_object_mut().unwrap().retain(|key, _| key != "name" && key != "email");
    app.post("/comments").acting_as(&ada).json(signed_in.clone()).await.assert_redirect();
    let again = Comment::query().order_by(Comment::id.desc()).first().await?.unwrap();
    assert_eq!(again.status, "approved");
    broadcasts.assert_broadcasted::<CommentPublished>();

    let mut spam = guest_comment(&post, "Buy now");
    spam["email"] = json!("spam@example.com");
    app.post("/comments").json(spam).await.assert_redirect();
    let spam = Comment::query().order_by(Comment::id.desc()).first().await?.unwrap();
    assert_eq!(spam.status, "spam");
    mail.assert_not_sent::<NewCommentEmail>();

    // With every comment held, even returning commenters wait.
    set_module_setting("comments", "approval", "all").await?;
    app.post("/comments").acting_as(&ada).json(signed_in).await.assert_redirect();
    let held = Comment::query().order_by(Comment::id.desc()).first().await?.unwrap();
    assert_eq!(held.status, "pending");

    Ok(())
}

/// A guest can type anyone's address: it never earns approval, and its spam never follows the
/// account it belongs to.
#[laravel::test]
async fn comments_3_a_typed_address_is_not_an_identity(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let ada = User::factory().create().await?;
    create!(Comment::factory() { page_id: post.id, user_id: Some(ada.id), email: "ada@example.com" }).await?;

    app.post("/comments").json(guest_comment(&post, "Posing as Ada")).await.assert_redirect();
    let mut posing = Comment::query().order_by(Comment::id.desc()).first().await?.unwrap();
    assert_eq!(posing.status, "pending");

    update!(posing { status: "spam" }).await?;
    let mut signed_in = guest_comment(&post, "Still me");
    signed_in.as_object_mut().unwrap().retain(|key, _| key != "name" && key != "email");
    app.post("/comments").acting_as(&ada).json(signed_in).await.assert_redirect();
    let real = Comment::query().order_by(Comment::id.desc()).first().await?.unwrap();
    assert_eq!(real.status, "approved");

    Ok(())
}

#[laravel::test]
async fn comments_4_bots_are_turned_away(app: Application) -> laravel::Result<()> {
    let post = post().await?;

    let mut trapped = guest_comment(&post, "Spam");
    trapped[honeypot::FIELD] = json!("http://spam.example");
    app.post("/comments")
        .json(trapped)
        .await
        .assert_invalid(&["form_token"]);

    let mut too_fast = guest_comment(&post, "Spam");
    too_fast["form_token"] = json!(honeypot::issue()?.token);
    app.post("/comments")
        .json(too_fast)
        .await
        .assert_invalid(&["form_token"]);

    app.post("/comments")
        .json(guest_comment(&post, "x"))
        .await
        .assert_invalid(&["body"]);
    let mut nameless = guest_comment(&post, "Who am I?");
    nameless["name"] = json!(null);
    nameless["email"] = json!(null);
    app.post("/comments")
        .json(nameless)
        .await
        .assert_invalid(&["name", "email"]);
    assert_eq!(Comment::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn comments_4_floods_hit_the_rate_limit(app: Application) -> laravel::Result<()> {
    let post = post().await?;

    for _ in 0..5 {
        app.post("/comments")
            .json(guest_comment(&post, "Hello there"))
            .await
            .assert_redirect();
    }
    app.post("/comments")
        .json(guest_comment(&post, "Hello there"))
        .await
        .assert_status(429);

    Ok(())
}

#[laravel::test]
async fn comments_5_settings_and_each_page_decide_where_comments_are_open(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let page = Page::factory().published().create().await?;
    let draft = Page::factory().post().create().await?;

    // Pages take no comments by default, and drafts never do.
    for closed in [&page, &draft] {
        app.post("/comments")
            .json(guest_comment(closed, "Hello"))
            .await
            .assert_invalid(&["body"]);
    }
    app.get(format!("/pages/{}", page.slug))
        .await
        .assert_inertia()
        .missing("sections.comments");

    // A page can switch them on, and a post off.
    for (page_id, value) in [(page.id, "on"), (post.id, "off")] {
        db::table("page_fields")
            .insert(values! { page_id: page_id, module: "comments", key: "comments", value: value })
            .await?;
    }
    app.post("/comments")
        .json(guest_comment(&page, "Hello"))
        .await
        .assert_redirect();
    app.post("/comments")
        .json(guest_comment(&post, "Hello"))
        .await
        .assert_invalid(&["body"]);

    // Only signed-in people, when the settings say so.
    set_module_setting("comments", "guests", "signed_in").await?;
    app.post("/comments")
        .json(guest_comment(&page, "Hello"))
        .await
        .assert_invalid(&["body"]);
    let reader = User::factory().create().await?;
    app.post("/comments")
        .acting_as(&reader)
        .json(json!({ "page_id": page.id, "body": "Signed in", "form_token": form_token() }))
        .await
        .assert_redirect();
    let signed_in = Comment::query().order_by(Comment::id.desc()).first().await?.unwrap();
    assert_eq!(
        (signed_in.user_id, signed_in.name.as_str()),
        (Some(reader.id), reader.name.as_str())
    );

    Ok(())
}

#[laravel::test]
async fn comments_6_replies_go_one_level_deep(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let top = create!(Comment::factory() { page_id: post.id }).await?;
    let reply = create!(Comment::factory() { page_id: post.id, parent_id: Some(top.id) }).await?;
    let held = create!(Comment::factory() { page_id: post.id, status: "pending" }).await?;

    let mut answer = guest_comment(&post, "Replying to a reply");
    answer["parent_id"] = json!(reply.id);
    app.post("/comments").json(answer).await.assert_redirect();
    let answer = Comment::query().order_by(Comment::id.desc()).first().await?.unwrap();
    assert_eq!(answer.parent_id, Some(top.id));

    let mut to_held = guest_comment(&post, "Replying to a held one");
    to_held["parent_id"] = json!(held.id);
    app.post("/comments").json(to_held).await.assert_invalid(&["body"]);

    let second = create!(Comment::factory() { page_id: post.id }).await?;
    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .equals("sections.comments.comments.0.id", top.id)
        .equals("sections.comments.comments.1.id", reply.id)
        .equals("sections.comments.comments.2.id", second.id);

    Ok(())
}

#[laravel::test]
async fn comments_7_only_moderators_reach_the_queue(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;
    let post = post().await?;
    let comment = create!(Comment::factory() { page_id: post.id, status: "pending" }).await?;

    app.get("/admin/comments").await.assert_redirect_to("/login");
    for user in [&editor, &customer] {
        app.get("/admin/comments").acting_as(user).await.assert_forbidden();
        app.put(format!("/admin/comments/{}", comment.id))
            .acting_as(user)
            .json(json!({ "status": "approved" }))
            .await
            .assert_forbidden();
        app.delete(format!("/admin/comments/{}", comment.id))
            .acting_as(user)
            .await
            .assert_forbidden();
    }
    assert_eq!(Comment::find_or_fail(comment.id).await?.status, "pending");

    let moderator = moderator().await?;
    app.put(format!("/admin/comments/{}", comment.id))
        .acting_as(&moderator)
        .json(json!({ "status": "spam" }))
        .await
        .assert_redirect();
    assert_eq!(Comment::find_or_fail(comment.id).await?.status, "spam");
    app.get("/admin/comments?status=spam")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("filter", "spam")
        .equals("comments.data.0.id", comment.id);

    Ok(())
}

#[laravel::test(app = comments_off)]
async fn comments_8_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    app.post("/comments")
        .json(guest_comment(&post, "Hello"))
        .await
        .assert_not_found();
    app.get("/admin/comments").await.assert_not_found();
    app.get(format!("/blog/{}", post.slug))
        .await
        .assert_inertia()
        .missing("sections.comments");

    Ok(())
}

fn comments_off() -> Application {
    with_module("comments", false).create()
}

/// GDPR-1 and GDPR-2 through `AccountHooks::personal_data` and `AccountHooks::forget`: a person's comments, as a
/// signed-in author or a guest with their address, are in their export and go with their account.
#[cfg(module = "accounts")]
#[laravel::test]
async fn comments_are_in_the_data_export_and_go_with_the_account(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "ada@example.com", password: "Correct-Horse-42" }).await?;
    let post = Page::factory().published().create().await?;
    create!(Comment::factory() { page_id: post.id, user_id: Some(user.id), body: "Signed in" }).await?;
    create!(Comment::factory() { page_id: post.id, email: "ada@example.com", body: "As a guest" }).await?;
    let other = create!(Comment::factory() { page_id: post.id, email: "bob@example.com" }).await?;

    let response = app
        .get("/settings/account/export")
        .acting_as(&user)
        .with_session(sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(data["modules"]["comments"].as_array().map(Vec::len), Some(2));

    app.delete("/settings/account")
        .acting_as(&user)
        .form([("password", "Correct-Horse-42")])
        .await
        .assert_redirect_to("/");

    let left: Vec<u64> = Comment::query().pluck(Comment::id).await?;
    assert_eq!(left, vec![other.id], "only other people's comments stay");

    Ok(())
}

/// Moderators see and change only the comments on the current site's pages.
#[laravel::test]
async fn comments_on_another_sites_pages_are_out_of_reach(app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    let page = create!(Page::factory().published() { slug: "shop-post", site_id: shop.id }).await?;
    let comment = create!(Comment::factory() { page_id: page.id, status: "pending" }).await?;
    let moderator = moderator().await?;

    app.get("/admin/comments")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("counts.pending", 0)
        .satisfies("comments.data", |rows: Vec<serde_json::Value>| rows.is_empty());
    app.put(format!("/admin/comments/{}", comment.id))
        .acting_as(&moderator)
        .json(json!({ "status": "approved" }))
        .await
        .assert_not_found();
    app.delete(format!("/admin/comments/{}", comment.id))
        .acting_as(&moderator)
        .await
        .assert_not_found();
    assert_eq!(Comment::find_or_fail(comment.id).await?.status, "pending");

    Ok(())
}

/// The assistant's tools list and moderate the queue as the admin screen does.
#[laravel::test]
async fn comments_tools_moderate_like_the_queue(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let config = laravel::config();
    let post = post().await?;
    let comment = create!(Comment::factory() { page_id: post.id, status: "pending" }).await?;

    let staff = staff_with(&["admin.access"]).await?;
    let refused = app::tools::call(&staff, &config, true, "comments_list", json!({})).await;
    assert!(refused.is_err(), "it takes comments.moderate");

    let moderator = moderator().await?;
    let listed = app::tools::call(&moderator, &config, true, "comments_list", json!({}))
        .await
        .unwrap();
    assert_eq!(listed["counts"]["pending"], 1);
    assert_eq!(listed["items"][0]["id"], comment.id);
    assert_eq!(listed["items"][0]["pageTitle"], post.title);

    let read_only = app::tools::call(
        &moderator,
        &config,
        false,
        "comments_moderate",
        json!({ "id": comment.id, "status": "approved" }),
    )
    .await;
    assert!(read_only.is_err(), "a read-only connection can't moderate");

    app::tools::call(
        &moderator,
        &config,
        true,
        "comments_moderate",
        json!({ "id": comment.id, "status": "approved" }),
    )
    .await
    .unwrap();
    assert!(Comment::find_or_fail(comment.id).await?.approved_at.is_some());
    broadcasts.assert_broadcasted::<CommentPublished>();
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "comment.approved", "subject_id": comment.id, "actor_id": moderator.id }),
    )
    .await;

    Ok(())
}

/// Comments are announced for plugins when they're posted and when they go live, the author as a
/// person.
#[laravel::test]
async fn comments_are_announced_for_plugins(app: Application) -> laravel::Result<()> {
    let post = post().await?;
    let moderator = moderator().await?;
    let events = laravel::event::fake();
    app.post("/comments").json(guest_comment(&post, "Lovely post.")).await.assert_redirect();
    let comment = Comment::query().first().await?.expect("kept");
    app.put(format!("/admin/comments/{}", comment.id))
        .acting_as(&moderator)
        .json(json!({ "status": "approved" }))
        .await
        .assert_redirect();
    for name in ["comment.created", "comment.approved"] {
        events.assert_dispatched_where::<app::events::Announced>(|event| {
            event.name == name
                && event.data["id"] == comment.id
                && event.data["page_title"] == post.title.as_str()
                && event.people == [("author", app::events::Person::Address("ada@example.com".into()))]
        });
    }
    Ok(())
}

#[laravel::test]
async fn comments_replies_are_moderated_with_what_they_answer(app: Application) -> laravel::Result<()> {
    let moderator = moderator().await?;
    let post = post().await?;
    let first =
        create!(Comment::factory() { page_id: post.id, status: "approved", name: "Ada", body: "Lovely post" }).await?;
    create!(Comment::factory() { page_id: post.id, status: "pending", parent_id: Some(first.id), body: "Agreed" })
        .await?;

    app.get("/admin/comments")
        .acting_as(&moderator)
        .await
        .assert_inertia()
        .equals("comments.data.0.replyingTo", "Ada: Lovely post");

    Ok(())
}
