//! Redirects staff manage, and the 404 log they're made from.

use app::models::User;
use cms_module_pages::models::{Page, PageRedirect};
use app::modules::redirects::models::{NotFoundPath, SiteRedirect};
use app::testing::staff_with;
use laravel::model::create;
use laravel::testing::prelude::*;

const BROWSER: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0";

async fn manager() -> laravel::Result<User> {
    staff_with(&["admin.access", "redirects.manage"]).await
}

fn redirect(from: &str, to: &str) -> serde_json::Value {
    json!({ "from_path": from, "to": to, "status": 301, "note": "Old campaign" })
}

#[laravel::test]
async fn redirects_1_staff_add_redirects_that_visitors_follow(app: Application) -> laravel::Result<()> {
    let staff = manager().await?;

    app.post("/admin/redirects")
        .acting_as(&staff)
        .json(redirect("/spring-sale/", "/pages/offers"))
        .await
        .assert_redirect();
    app.post("/admin/redirects")
        .acting_as(&staff)
        .json(json!({ "from_path": "/docs", "to": "https://docs.example.org/start", "status": 302 }))
        .await
        .assert_redirect();

    app.get("/spring-sale?utm_source=x")
        .await
        .assert_status(301)
        .assert_redirect_to("/pages/offers");
    app.get("/docs")
        .await
        .assert_status(302)
        .assert_redirect_to("https://docs.example.org/start");

    let sale = SiteRedirect::for_path("/spring-sale").await?.unwrap();
    assert_eq!(sale.hits, 1);
    assert!(sale.last_hit_at.is_some());
    assert_eq!(sale.note.as_deref(), Some("Old campaign"));

    app.assert_database_has(
        "audit_logs",
        json!({ "event": "redirect.created", "actor_id": staff.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn redirects_2_live_pages_win_over_redirects(app: Application) -> laravel::Result<()> {
    let staff = manager().await?;
    create!(Page::factory().published() { title: "About", slug: "about" }).await?;

    app.post("/admin/redirects")
        .acting_as(&staff)
        .json(redirect("/pages/about", "/pages/elsewhere"))
        .await
        .assert_redirect();

    app.get("/pages/about").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn redirects_3_loops_chains_and_system_paths_are_refused(app: Application) -> laravel::Result<()> {
    let staff = manager().await?;
    create!(SiteRedirect {
        from_path: "/a",
        to: "/b",
        status: 301i64,
        hits: 0i64
    })
    .await?;

    for (from, to, field) in [
        ("/admin/users", "/pages/x", "from_path"),
        ("/login", "/pages/x", "from_path"),
        ("/settings/profile", "/pages/x", "from_path"),
        ("not-a-path", "/pages/x", "from_path"),
        ("/same", "/same/", "to"),
        // b → a would loop with a → b; c → a would chain.
        ("/b", "/a", "to"),
        ("/c", "/a", "to"),
        ("/a", "/x", "from_path"),
        ("/d", "javascript:alert(1)", "to"),
        ("/e", "//evil.example/", "to"),
    ] {
        app.post("/admin/redirects")
            .acting_as(&staff)
            .json(redirect(from, to))
            .await
            .assert_invalid(&[field]);
    }
    app.post("/admin/redirects")
        .acting_as(&staff)
        .json(json!({ "from_path": "/f", "to": "/g", "status": 307 }))
        .await
        .assert_invalid(&["status"]);

    assert_eq!(SiteRedirect::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn redirects_4_404s_are_counted_without_visitor_details(app: Application) -> laravel::Result<()> {
    app.get("/old-page?email=someone@example.com")
        .header("user-agent", BROWSER)
        .with_ip([203, 0, 113, 7])
        .await
        .assert_not_found();
    app.get("/old-page/")
        .header("user-agent", BROWSER)
        .await
        .assert_not_found();
    // Bots, the admin and other methods aren't logged.
    app.get("/wp-login.php")
        .header("user-agent", "Mozilla/5.0 (compatible; bingbot/2.0)")
        .await
        .assert_not_found();
    app.get("/wp-login.php")
        .header("user-agent", "python-requests/2.31")
        .await
        .assert_not_found();
    app.get("/admin/nothing-here").header("user-agent", BROWSER).await;

    let logged = NotFoundPath::query().get().await?;
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].path, "/old-page");
    assert_eq!(logged[0].hits, 2);

    let columns: Vec<String> = laravel::db::table("not_found_paths")
        .select(["path"])
        .pluck("path")
        .await?;
    assert!(!format!("{columns:?}").contains("someone@example.com"));

    Ok(())
}

#[laravel::test]
async fn redirects_5_a_404_becomes_a_redirect(app: Application) -> laravel::Result<()> {
    let staff = manager().await?;
    app.get("/old-page")
        .header("user-agent", BROWSER)
        .await
        .assert_not_found();

    app.get("/admin/not-found")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .component("admin/not-found/Index")
        .equals("paths.data.0.path", "/old-page");

    app.get("/admin/redirects/create?from=/old-page")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("from", "/old-page");

    app.post("/admin/redirects")
        .acting_as(&staff)
        .json(redirect("/old-page", "/pages/new"))
        .await
        .assert_redirect();

    app.assert_database_count("not_found_paths", 0).await;
    app.get("/old-page").await.assert_redirect_to("/pages/new");

    Ok(())
}

#[laravel::test]
async fn redirects_6_staff_edit_and_delete_and_see_page_moves(app: Application) -> laravel::Result<()> {
    let staff = manager().await?;
    let page = create!(Page::factory().published() { title: "Team", slug: "team" }).await?;
    PageRedirect::remember(page.site_id, page.id, "", "people", "team").await?;
    let existing = create!(SiteRedirect {
        from_path: "/a",
        to: "/b",
        status: 301i64,
        hits: 0i64
    })
    .await?;

    app.get("/admin/redirects")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("redirects.data.0.from_path", "/a")
        .equals("pageMoves.0.fromPath", "/pages/people")
        .equals("pageMoves.0.to", "/pages/team");

    app.put(format!("/admin/redirects/{}", existing.id))
        .acting_as(&staff)
        .json(json!({ "from_path": "/a", "to": "/c", "status": 302 }))
        .await
        .assert_redirect();
    let saved = SiteRedirect::find(existing.id).await?.unwrap();
    assert_eq!((saved.to.as_str(), saved.status), ("/c", 302));

    app.delete(format!("/admin/redirects/{}", existing.id))
        .acting_as(&staff)
        .await
        .assert_redirect();
    app.assert_database_count("redirects", 0).await;
    app.assert_database_has("audit_logs", json!({ "event": "redirect.deleted" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn redirects_7_only_staff_with_the_permission_manage_them(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/redirects").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/not-found").acting_as(&editor).await.assert_forbidden();
    app.post("/admin/redirects")
        .acting_as(&editor)
        .json(redirect("/x", "/y"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn redirects_8_old_404s_are_pruned(app: Application) -> laravel::Result<()> {
    app.get("/old").header("user-agent", BROWSER).await.assert_not_found();
    app.travel(31.days());
    app.get("/recent")
        .header("user-agent", BROWSER)
        .await
        .assert_not_found();

    assert_eq!(NotFoundPath::prune().await?, 1);
    let left: Vec<String> = NotFoundPath::query()
        .get()
        .await?
        .into_iter()
        .map(|path| path.path)
        .collect();
    assert_eq!(left, vec!["/recent".to_owned()]);

    Ok(())
}

#[laravel::test]
async fn redirects_9_old_404s_are_pruned_on_the_kernels_schedule(app: Application) {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("redirects:prune");
}

fn switched_off() -> Application {
    app::testing::with_module("redirects", false).create()
}

#[laravel::test(app = switched_off)]
async fn redirects_10_switched_off_404s_are_left_alone(app: Application) -> laravel::Result<()> {
    create!(SiteRedirect {
        from_path: "/spring-sale",
        to: "/pages/offers",
        status: 301i64,
        hits: 0i64,
    })
    .await?;
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/spring-sale").header("user-agent", BROWSER).await.assert_not_found();
    assert_eq!(NotFoundPath::query().count().await?, 0);
    app.get("/admin/redirects").acting_as(&admin).await.assert_not_found();

    Ok(())
}

/// The assistant adds and removes redirects through the admin's checks, and reads the 404 log.
#[laravel::test]
async fn redirects_tools_add_remove_and_read_404s(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    create!(NotFoundPath { path: "/old-offer", hits: 9i64 }).await?;
    create!(NotFoundPath { path: "/typo", hits: 2i64 }).await?;

    let staff = staff_with(&["admin.access"]).await?;
    assert!(
        app::tools::call(&staff, &config, true, "redirects_not_found", json!({}))
            .await
            .is_err()
    );

    let manager = manager().await?;
    let log = app::tools::call(&manager, &config, false, "redirects_not_found", json!({}))
        .await
        .unwrap();
    assert_eq!(log["paths"][0]["path"], "/old-offer");

    let refused = app::tools::call(
        &manager,
        &config,
        true,
        "redirects_create",
        json!({ "from_path": "/admin/secret", "to": "/pages/x" }),
    )
    .await
    .unwrap_err();
    assert!(refused.starts_with("That wasn't saved. from_path:"), "{refused}");

    let created = app::tools::call(
        &manager,
        &config,
        true,
        "redirects_create",
        json!({ "from_path": "/old-offer", "to": "/pages/offers" }),
    )
    .await
    .unwrap();
    let redirect = SiteRedirect::for_path("/old-offer").await?.expect("it was added");
    assert_eq!((created["created"]["id"].as_u64(), redirect.status), (Some(redirect.id), 301));
    app.assert_database_missing("not_found_paths", json!({ "path": "/old-offer" })).await;
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "redirect.created", "subject_id": redirect.id, "actor_id": manager.id }),
    )
    .await;
    let listed = app::tools::call(&manager, &config, false, "redirects_list", json!({})).await.unwrap();
    assert_eq!(listed["redirects"][0]["from_path"], "/old-offer");

    app::tools::call(&manager, &config, true, "redirects_delete", json!({ "id": redirect.id }))
        .await
        .unwrap();
    assert!(SiteRedirect::for_path("/old-offer").await?.is_none());
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "redirect.deleted", "subject_id": redirect.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn redirects_11_each_site_has_its_own_redirects_and_404s(app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    let staff = manager().await?;
    let in_shop = json!({ "admin_site": shop.id });

    app.post("/admin/redirects")
        .acting_as(&staff)
        .with_session(in_shop.clone())
        .json(redirect("/old-shop", "/pages/new"))
        .await
        .assert_redirect();
    // The same path may redirect elsewhere on the main site.
    app.post("/admin/redirects")
        .acting_as(&staff)
        .json(redirect("/old-shop", "/pages/elsewhere"))
        .await
        .assert_redirect();

    app.get("/old-shop")
        .header("host", "shop.test")
        .await
        .assert_redirect_to("/pages/new");
    app.get("/old-shop").await.assert_redirect_to("/pages/elsewhere");

    app.get("/gone").header("host", "shop.test").header("user-agent", BROWSER).await.assert_not_found();
    let missing = NotFoundPath::first_where(NotFoundPath::path.eq("/gone")).await?.expect("the 404 was counted");
    assert_eq!(missing.site_id, shop.id);

    let shop_redirect = SiteRedirect::query()
        .filter(SiteRedirect::site_id.eq(shop.id))
        .first()
        .await?
        .expect("the shop's redirect");
    app.get(format!("/admin/redirects/{}/edit", shop_redirect.id))
        .acting_as(&staff)
        .await
        .assert_not_found();
    app.delete(format!("/admin/not-found/{}", missing.id))
        .acting_as(&staff)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn redirects_12_the_404_log_puts_the_most_hit_first_and_a_fix_returns_to_it(
    app: Application,
) -> laravel::Result<()> {
    let staff = manager().await?;
    create!(NotFoundPath { path: "/rare", hits: 1i64 }).await?;
    create!(NotFoundPath { path: "/popular", hits: 40i64 }).await?;

    app.get("/admin/not-found")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .equals("paths.data.0.path", "/popular")
        .equals("paths.data.1.path", "/rare");

    let mut from_log = redirect("/popular", "/pages/offers");
    from_log["from_log"] = json!(true);
    app.post("/admin/redirects")
        .acting_as(&staff)
        .json(from_log)
        .await
        .assert_redirect_to("/admin/not-found");
    app.post("/admin/redirects")
        .acting_as(&staff)
        .json(redirect("/by-hand", "/pages/offers"))
        .await
        .assert_redirect_to("/admin/redirects");

    Ok(())
}

#[laravel::test]
async fn redirects_13_the_list_is_searched_by_either_address(app: Application) -> laravel::Result<()> {
    let staff = manager().await?;
    for (from, to) in [("/spring", "/pages/offers"), ("/team-old", "/pages/team"), ("/x", "/pages/offers-2")] {
        create!(SiteRedirect { from_path: from, to: to, status: 301i64, hits: 0i64 }).await?;
    }

    app.get("/admin/redirects?search=offers")
        .acting_as(&staff)
        .await
        .assert_inertia()
        .has_count("redirects.data", 2)
        .equals("search", "offers");

    Ok(())
}
