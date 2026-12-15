//! The profiles module: members turn on a public page about themselves, visitors see it with what
//! other modules add, and staff hide one (docs/features/profiles.md, PROFILE-1 to PROFILE-8).

use app::models::{AuditLog, User};
use app::modules::comments::models::Comment;
#[cfg(module = "notifications")]
use app::modules::notifications::delivery::NoticeEmail;
use app::modules::profiles::models::Profile;
use app::modules::reports::models::Report;
use app::testing::{staff_with, sudo, with_module};
use cms_module_pages::models::Page;
use laravel::http::client::Attachment;
#[cfg(module = "notifications")]
use laravel::mail;
use laravel::model::{create, update};
use laravel::storage;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

async fn manager() -> laravel::Result<User> {
    staff_with(&["admin.access", "profiles.manage"]).await
}

fn form(handle: &str) -> serde_json::Value {
    json!({
        "handle": handle,
        "display_name": "Mina Sato",
        "bio": "Gardener.\nWeekend baker.",
        "link_labels": ["Blog"],
        "link_urls": ["https://mina.example"],
        "public": true,
        "searchable": false,
    })
}

async fn save(app: &Application, member: &User, body: serde_json::Value) -> TestResponse {
    app.put("/settings/public-profile").acting_as(member).json(body).await
}

/// A member with a public profile at `/people/{handle}`.
async fn member_at(app: &Application, handle: &str) -> laravel::Result<(User, Profile)> {
    let member = User::factory().create().await?;
    save(app, &member, form(handle)).await.assert_redirect();
    let profile = Profile::of(member.id).await?.expect("saved");
    Ok((member, profile))
}

/// PROFILE-1: nobody sees a profile until its member turns it on, nor while staff hide it or the
/// member is suspended.
#[laravel::test]
async fn profiles_1_a_profile_is_seen_only_while_its_member_shows_it(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    app.get("/settings/public-profile")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("settings/PublicProfile");
    app.get("/settings/public-profile").await.assert_redirect_to("/login");

    let before = app.get("/settings/public-profile").acting_as(&member).await;
    assert_eq!(before.assert_inertia().prop("saved"), Some(&json!(false)));
    save(&app, &member, json!({ "handle": "mina", "display_name": "Mina", "public": false })).await.assert_redirect();
    app.get("/people/mina").await.assert_not_found();
    // Saved but off: a picture may be added already.
    let after = app.get("/settings/public-profile").acting_as(&member).await;
    assert_eq!(after.assert_inertia().prop("saved"), Some(&json!(true)));

    save(&app, &member, form("mina")).await.assert_redirect();
    let page = app.get("/people/mina").await;
    let page = page.assert_inertia();
    page.component("profiles/Show");
    let shown = page.prop("profile").expect("profile");
    assert_eq!(shown["displayName"], "Mina Sato");
    assert_eq!(shown["bio"], "Gardener.\nWeekend baker.");
    assert_eq!(shown["links"][0]["url"], "https://mina.example");
    assert_eq!(page.prop("own"), Some(&json!(false)));
    // Handles are matched however they're typed. Members see no Report link on their own page.
    let mine = app.get("/people/MINA").acting_as(&member).await;
    assert_eq!(mine.assert_inertia().prop("own"), Some(&json!(true)));

    let mut profile = Profile::of(member.id).await?.expect("saved");
    update!(profile { hidden_at: Some(laravel::now().timestamp()) }).await?;
    app.get("/people/mina").await.assert_not_found();
    update!(profile { hidden_at: None::<laravel::time::Timestamp> }).await?;

    let mut member = member;
    update!(member { suspended_at: Some(laravel::now().timestamp()) }).await?;
    app.get("/people/mina").await.assert_not_found();

    Ok(())
}

/// PROFILE-2: handles are short, plain, unique, and never sound like the site or its staff.
#[laravel::test]
async fn profiles_2_handles_are_plain_unique_and_not_official(app: Application) -> laravel::Result<()> {
    let (_, _) = member_at(&app, "mina").await?;
    create!(User::factory().admin() { name: "Ada Lovelace" }).await?;
    let member = User::factory().create().await?;

    for handle in ["mi", "Mina Sato", "9lives", "settings", "admin-mina", "support", "mina", "ada-lovelace"] {
        save(&app, &member, form(handle)).await.assert_invalid(&["handle"]);
    }
    let mut taken = form("ada");
    taken["display_name"] = json!("ada lovelace");
    save(&app, &member, taken).await.assert_invalid(&["display_name"]);
    assert!(Profile::of(member.id).await?.is_none());

    save(&app, &member, form("Mina_2")).await.assert_redirect();
    assert_eq!(Profile::of(member.id).await?.expect("saved").handle, "mina_2");

    Ok(())
}

/// Staff may use their own name on their own profile.
#[laravel::test]
async fn profiles_3_staff_keep_their_own_name(app: Application) -> laravel::Result<()> {
    let admin = create!(User::factory().admin() { name: "Ada Lovelace" }).await?;
    let mut mine = form("ada");
    mine["display_name"] = json!("Ada Lovelace");
    save(&app, &admin, mine).await.assert_redirect();

    Ok(())
}

/// PROFILE-3: the bio and links are bounded, and links are web addresses only.
#[laravel::test]
async fn profiles_4_bios_and_links_are_bounded(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    let mut long = form("mina");
    long["bio"] = json!("x".repeat(601));
    save(&app, &member, long).await.assert_invalid(&["bio"]);
    // Nothing that reorders text or hides in it.
    let mut reversed = form("mina");
    reversed["display_name"] = json!("Mina\u{202E}fdp.exe");
    save(&app, &member, reversed).await.assert_invalid(&["display_name"]);
    let mut blank = form("mina");
    blank["display_name"] = json!("   ");
    save(&app, &member, blank).await.assert_invalid(&["display_name"]);

    for url in ["javascript:alert(1)", "ftp://files.example", "data:text/html,hi", "//evil.example", "mina.example"] {
        let mut bad = form("mina");
        bad["link_urls"] = json!([url]);
        save(&app, &member, bad).await.assert_invalid(&["links"]);
    }
    let mut many = form("mina");
    many["link_labels"] = json!(["a", "b", "c", "d", "e", "f"]);
    many["link_urls"] = json!(vec!["https://mina.example"; 6]);
    save(&app, &member, many).await.assert_invalid(&["links"]);

    // Empty rows are dropped rather than refused.
    let mut blanks = form("mina");
    blanks["link_labels"] = json!(["", "Blog"]);
    blanks["link_urls"] = json!(["", " https://mina.example "]);
    save(&app, &member, blanks).await.assert_redirect();
    let links = Profile::of(member.id).await?.expect("saved").link_list();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].url, "https://mina.example");

    Ok(())
}

/// PROFILE-4: any readable image becomes a small square WebP, the old one is deleted, and other files
/// are refused.
#[laravel::test]
async fn profiles_5_avatars_are_reencoded_and_replaced(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let member = User::factory().create().await?;

    // There's no profile to put it on yet.
    app.post("/settings/public-profile/avatar")
        .acting_as(&member)
        .attach("avatar", Attachment::fake_image("me.png", 800, 600))
        .await
        .assert_invalid(&["avatar"]);

    save(&app, &member, form("mina")).await.assert_redirect();
    app.post("/settings/public-profile/avatar")
        .acting_as(&member)
        .attach("avatar", Attachment::fake_image("me.png", 800, 600))
        .await
        .assert_redirect();
    let first = Profile::of(member.id).await?.expect("saved").avatar_path.expect("an avatar");
    assert!(first.starts_with("profiles/") && first.ends_with(".webp"), "{first}");
    disk.assert_exists(&first).await;

    app.post("/settings/public-profile/avatar")
        .acting_as(&member)
        .attach("avatar", Attachment::from_data(b"<svg onload=alert(1)>".to_vec(), "me.svg"))
        .await
        .assert_invalid(&["avatar"]);

    app.post("/settings/public-profile/avatar")
        .acting_as(&member)
        .attach("avatar", Attachment::fake_image("new.png", 300, 300))
        .await
        .assert_redirect();
    let second = Profile::of(member.id).await?.expect("saved").avatar_path.expect("an avatar");
    assert_ne!(first, second);
    disk.assert_missing(&first).await;
    disk.assert_exists(&second).await;
    let shown = app.get("/people/mina").await;
    let shown = shown.assert_inertia();
    let shown = shown.prop("profile").expect("profile");
    assert_eq!(shown["avatarUrl"], format!("/storage/{second}"));

    app.delete("/settings/public-profile/avatar").acting_as(&member).await.assert_redirect();
    disk.assert_missing(&second).await;
    assert!(Profile::of(member.id).await?.expect("saved").avatar_path.is_none());

    Ok(())
}

/// PROFILE-5: search engines are kept away unless the member lets them, and only then is it in the
/// sitemap.
#[laravel::test]
async fn profiles_6_search_engines_find_only_who_chose_it(app: Application) -> laravel::Result<()> {
    let (member, _) = member_at(&app, "mina").await?;
    app.get("/people/mina").await.assert_ok().assert_head().has("robots");
    // The layout writes the head again in the browser from these.
    let page = app.get("/people/mina").await;
    let page = page.assert_inertia();
    assert_eq!(page.prop("noindex"), Some(&json!(true)));
    assert_eq!(page.prop("description"), Some(&json!("Gardener.")));
    assert!(!app.get("/sitemap.xml").await.text().contains("/people/mina"));

    let mut findable = form("mina");
    findable["searchable"] = json!(true);
    save(&app, &member, findable).await.assert_redirect();
    app.get("/people/mina").await.assert_ok().assert_head().missing("robots");
    let page = app.get("/people/mina").await;
    assert_eq!(page.assert_inertia().prop("noindex"), Some(&json!(false)));
    assert!(app.get("/sitemap.xml").await.text().contains("/people/mina"));

    // Suspending the member takes it out of the cached sitemap, from the users admin or the queue.
    let admin = User::factory().admin().with_two_factor().create().await?;
    let account = |suspended: bool| {
        json!({ "name": member.name, "email": member.email, "role": "user", "suspended": suspended })
    };
    for suspended in [true, false] {
        app.put(format!("/admin/users/{}", member.id))
            .acting_as(&admin)
            .with_session(sudo())
            .json(account(suspended))
            .await
            .assert_redirect();
        assert_eq!(app.get("/sitemap.xml").await.text().contains("/people/mina"), !suspended);
    }
    let profile = Profile::of(member.id).await?.expect("saved");
    app.post("/reports")
        .acting_as(&User::factory().create().await?)
        .json(json!({ "module": "profiles", "kind": "profile", "subject_id": profile.id, "reason": "spam", "note": "" }))
        .await
        .assert_redirect();
    app.post(format!("/admin/reports/profiles.profile.{}/suspension", profile.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();
    assert!(!app.get("/sitemap.xml").await.text().contains("/people/mina"));
    let mut member = User::find_or_fail(member.id).await?;
    update!(member { suspended_at: None::<laravel::time::Timestamp> }).await?;

    // Turning the profile off takes the choice with it.
    let mut off = form("mina");
    off["public"] = json!(false);
    off["searchable"] = json!(true);
    save(&app, &member, off).await.assert_redirect();
    assert!(!Profile::of(member.id).await?.expect("saved").searchable);

    Ok(())
}

/// PROFILE-6: staff with the permission hide and show profiles; it's audited and the member is told.
#[laravel::test]
async fn profiles_7_staff_hide_and_show_profiles(app: Application) -> laravel::Result<()> {
    #[cfg(module = "notifications")]
    let mail = mail::fake();
    let (member, profile) = member_at(&app, "mina").await?;
    let manager = manager().await?;
    let editor = staff_with(&["admin.access"]).await?;

    let list = app.get("/admin/profiles?search=MIN").acting_as(&manager).await;
    let list = list.assert_inertia();
    list.component("admin/profiles/Index");
    assert_eq!(list.prop("profiles").expect("profiles")["data"][0]["handle"], "mina");
    app.get("/admin/profiles").acting_as(&editor).await.assert_forbidden();
    app.put(format!("/admin/profiles/{}", profile.id))
        .acting_as(&editor)
        .json(json!({ "hidden": true }))
        .await
        .assert_forbidden();

    app.put(format!("/admin/profiles/{}", profile.id))
        .acting_as(&manager)
        .json(json!({ "hidden": true }))
        .await
        .assert_redirect();
    app.get("/people/mina").await.assert_not_found();
    // Saving the form again doesn't undo what staff decided.
    save(&app, &member, form("mina")).await.assert_redirect();
    app.get("/people/mina").await.assert_not_found();
    let settings = app.get("/settings/public-profile").acting_as(&member).await;
    assert_eq!(settings.assert_inertia().prop("hidden"), Some(&json!(true)), "the member sees it's hidden");

    app.put(format!("/admin/profiles/{}", profile.id))
        .acting_as(&manager)
        .json(json!({ "hidden": false }))
        .await
        .assert_redirect();
    app.get("/people/mina").await.assert_ok();

    let events: Vec<String> = AuditLog::query()
        .filter(AuditLog::event.like("profile.%"))
        .order_by(AuditLog::id)
        .get()
        .await?
        .into_iter()
        .map(|entry| entry.event)
        .collect();
    assert_eq!(events, ["profile.hidden", "profile.shown"]);
    #[cfg(module = "notifications")]
    for text in [
        "Staff hid your public profile. Nobody else can see it until they show it again.",
        "Staff showed your public profile again.",
    ] {
        mail.assert_queued_where::<NoticeEmail>(|queued| queued.has_to(&member.email) && queued.mailable().text == text);
    }

    Ok(())
}

/// PROFILE-7: members report a profile they can see; hiding it from the queue hides it.
#[laravel::test]
async fn profiles_8_reported_profiles_are_hidden_from_the_queue(app: Application) -> laravel::Result<()> {
    let (_, profile) = member_at(&app, "mina").await?;
    let reporter = User::factory().create().await?;
    let report = json!({ "module": "profiles", "kind": "profile", "subject_id": profile.id, "reason": "spam", "note": "" });

    app.post("/reports").acting_as(&reporter).json(report.clone()).await.assert_redirect();
    assert_eq!(Report::query().count().await?, 1);

    let staff = staff_with(&["admin.access", "reports.manage"]).await?;
    app.put(format!("/admin/reports/profiles.profile.{}", profile.id))
        .acting_as(&staff)
        .json(json!({ "action": "hide" }))
        .await
        .assert_redirect();
    app.get("/people/mina").await.assert_not_found();

    // A hidden profile can't be reported again.
    let other = User::factory().create().await?;
    app.post("/reports").acting_as(&other).json(report).await.assert_not_found();

    Ok(())
}

/// PROFILE-8: the data export has the profile, and forgetting the member deletes it and the avatar.
#[laravel::test]
async fn profiles_9_profiles_go_with_their_member(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let (member, _) = member_at(&app, "mina").await?;
    app.post("/settings/public-profile/avatar")
        .acting_as(&member)
        .attach("avatar", Attachment::fake_image("me.png", 64, 64))
        .await
        .assert_redirect();
    let avatar = Profile::of(member.id).await?.expect("saved").avatar_path.expect("an avatar");

    let data = app::modules::personal_data(&member).await?;
    assert_eq!(data["profiles"][0]["handle"], "mina", "{data:?}");
    assert!(data["profiles"][0]["hidden_by_staff_at"].is_null());

    app::modules::forget(&member).await?;
    assert_eq!(Profile::query().count().await?, 0);
    disk.assert_missing(&avatar).await;

    Ok(())
}

/// Other modules add to a profile: the comments module lists the member's latest approved comments
/// on live pages, never others.
#[laravel::test]
async fn profiles_10_comments_show_on_their_authors_profile(app: Application) -> laravel::Result<()> {
    let (member, _) = member_at(&app, "mina").await?;
    let post = Page::factory().published().post().create().await?;
    let draft = Page::factory().post().create().await?;
    let shown = create!(Comment::factory() { page_id: post.id, user_id: Some(member.id), body: "Lovely tomatoes" }).await?;
    create!(Comment::factory() { page_id: post.id, user_id: Some(member.id), body: "Waiting", status: "pending" }).await?;
    create!(Comment::factory() { page_id: draft.id, user_id: Some(member.id), body: "On a draft" }).await?;
    create!(Comment::factory() { page_id: post.id, body: "Someone else" }).await?;

    let page = app.get("/people/mina").await;
    let page = page.assert_inertia();
    let sections = page.prop("sections").expect("sections");
    assert_eq!(sections[0]["module"], "comments", "{sections}");
    let items = sections[0]["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "{sections}");
    assert_eq!(items[0]["excerpt"], "Lovely tomatoes");
    assert!(items[0]["url"].as_str().unwrap().ends_with(&format!("#comment-{}", shown.id)));

    Ok(())
}

/// Assistants find and hide profiles through the same checks as the screen.
#[laravel::test]
async fn profiles_11_assistants_list_and_hide_with_the_permission(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let (_, profile) = member_at(&app, "mina").await?;

    let staff = staff_with(&["admin.access"]).await?;
    assert!(app::tools::call(&staff, &config, false, "profiles_list", json!({})).await.is_err());

    let manager = manager().await?;
    let listed = app::tools::call(&manager, &config, false, "profiles_list", json!({ "search": "mina" })).await.expect("listed");
    assert_eq!(listed["profiles"][0]["id"], profile.id, "{listed}");
    app::tools::call(&manager, &config, true, "profiles_hide", json!({ "id": profile.id, "hidden": true })).await.expect("hidden");
    app.get("/people/mina").await.assert_not_found();

    Ok(())
}

fn profiles_off() -> Application {
    with_module("profiles", false).create()
}

#[laravel::test(app = profiles_off)]
async fn profiles_12_switched_off_nothing_is_served(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    app.get("/settings/public-profile").acting_as(&member).await.assert_not_found();
    app.get("/people/mina").await.assert_not_found();
    app.get("/admin/profiles").acting_as(&manager().await?).await.assert_not_found();

    Ok(())
}
