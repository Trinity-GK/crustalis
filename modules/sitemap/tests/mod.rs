//! The sitemap module: `/sitemap.xml` gathers every running module's public pages, and staff choose
//! which pages and groups to leave out and which addresses to add (docs/features/sitemap.md).

use app::models::User;
use app::testing::{staff_with, with_module};
use cms_module_pages::models::{Page, PageTranslation, Tag};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

async fn manager() -> laravel::Result<User> {
    staff_with(&["admin.access", "sitemap.manage"]).await
}

/// The site's address, as the sitemap starts every address with it.
fn base() -> String {
    app::support::seo::site_base()
}

async fn sitemap(app: &Application) -> String {
    app.get("/sitemap.xml").await.assert_ok().text()
}

#[laravel::test]
async fn sitemap_1_lists_live_pages_and_every_modules_public_pages(app: Application) -> laravel::Result<()> {
    let live = Page::factory().published().create().await?;
    let draft = Page::factory().create().await?;
    let trashed = Page::factory().published().trashed().create().await?;
    create!(Page::factory().published() { slug: "hidden", noindex: true }).await?;
    let tag = create!(Tag { name: "Garden", slug: "garden" }).await?;
    live.tags().attach(&tag).await?;
    let unused = create!(Tag { name: "Unused", slug: "unused" }).await?;
    draft.tags().attach(&unused).await?;
    // The events module serves its list itself, so it's listed once, by that module.
    create!(Page::factory().published() { content_type: "event", slug: "fair", title: "Fair" }).await?;

    let xml = app
        .get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .text();
    assert!(xml.contains(&format!("<loc>{}/</loc>", base())), "{xml}");
    assert!(xml.contains(&format!("/pages/{}</loc>", live.slug)));
    assert!(!xml.contains(&format!("/pages/{}<", draft.slug)));
    assert!(!xml.contains(&format!("/pages/{}<", trashed.slug)));
    assert!(!xml.contains("/pages/hidden"));
    assert!(xml.contains("/tags/garden</loc>"));
    assert!(!xml.contains("/tags/unused"));
    // Modules that serve pages of their own list them too.
    assert!(xml.contains("/contact</loc>"));
    assert!(xml.contains("/events</loc>"));
    assert!(xml.contains("/events/fair</loc>"));
    assert_eq!(xml.matches("/events</loc>").count(), 1);
    let screen = app.get("/admin/sitemap").acting_as(&manager().await?).await;
    let inertia = screen.assert_inertia();
    let groups = inertia.prop("groups").expect("groups");
    let events_lists: Vec<&serde_json::Value> = groups
        .as_array()
        .expect("groups")
        .iter()
        .flat_map(|group| group["pages"].as_array().expect("pages"))
        .filter(|page| page["path"] == "/events")
        .collect();
    assert_eq!(events_lists.len(), 1, "{groups}");

    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_see(&format!("Sitemap: {}/sitemap.xml", base()))
        .assert_see("Disallow: /settings");

    Ok(())
}

#[laravel::test]
async fn sitemap_2_posts_nested_pages_and_translations_are_listed(app: Application) -> laravel::Result<()> {
    create!(Page::factory().post().published() { slug: "launch", title: "Launch day", body: "We launched." }).await?;
    create!(Page::factory().post() { slug: "secret", title: "Secret launch", body: "Not yet." }).await?;
    let about = create!(Page::factory().published() { slug: "about" }).await?;
    create!(Page::factory().published() { slug: "team", parent_id: Some(about.id) }).await?;
    let welcome = create!(Page::factory().published() { slug: "welcome", title: "Welcome" }).await?;
    create!(PageTranslation {
        page_id: welcome.id,
        locale: "ja",
        title: "ようこそ",
        slug: "youkoso",
        body: "…",
    })
    .await?;
    let draft = Page::factory().create().await?;
    create!(PageTranslation {
        page_id: draft.id,
        locale: "ja",
        title: "下書き",
        slug: "shitagaki",
        body: "…",
    })
    .await?;

    let xml = sitemap(&app).await;
    assert!(xml.contains("/blog/launch</loc>"));
    assert!(xml.contains("/blog</loc>"));
    assert!(!xml.contains("secret"));
    assert!(xml.contains("/pages/about/team</loc>"));
    assert!(xml.contains("/ja/pages/youkoso</loc>"));
    assert!(xml.contains(r#"hreflang="en" href=""#) && xml.contains(r#"/pages/welcome"/>"#));
    assert!(!xml.contains("shitagaki"));
    // Each address once.
    assert_eq!(xml.matches("/pages/welcome</loc>").count(), 1);

    Ok(())
}

/// Page content changes show in the sitemap at once, and a scheduled page joins it when it goes
/// live.
#[laravel::test]
async fn sitemap_3_the_sitemap_follows_edits_at_once(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = create!(Page::factory().published() { title: "First", slug: "news", body: "one" }).await?;
    sitemap(&app).await;

    app.put(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor)
        .form([("title", "ニュース"), ("slug", "nyusu"), ("body", "本文")])
        .await
        .assert_redirect();
    assert!(sitemap(&app).await.contains("/ja/pages/nyusu"));

    app.delete(format!("/admin/pages/{}/translations/ja", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(!sitemap(&app).await.contains("/ja/pages/nyusu"));

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "title": "First", "slug": "news", "body": "one", "status": "draft" }))
        .await
        .assert_redirect();
    assert!(!sitemap(&app).await.contains("/pages/news"));

    let at = laravel::now().plus(2.hours()).timestamp();
    app.post("/admin/pages")
        .acting_as(&editor)
        .json(json!({ "title": "Launch", "slug": "launch", "body": "soon", "status": "published", "published_at": at }))
        .await
        .assert_redirect_contains("/admin/pages/");
    assert!(!sitemap(&app).await.contains("launch"));
    app.travel(3.hours());
    app.command("pages:publish-scheduled").await.assert_successful();
    assert!(sitemap(&app).await.contains("launch"));

    Ok(())
}

#[laravel::test]
async fn sitemap_4_staff_leave_pages_and_groups_out_and_add_addresses(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    let about = create!(Page::factory().published() { slug: "about", title: "About us" }).await?;
    let team = create!(Page::factory().published() { slug: "team", title: "Team" }).await?;
    create!(Page::factory().post().published() { slug: "launch", title: "Launch" }).await?;

    let screen = app.get("/admin/sitemap").acting_as(&manager).await;
    let inertia = screen.assert_inertia();
    let groups = inertia.component("admin/sitemap/Index").prop("groups").expect("groups").clone();
    let pages = groups
        .as_array()
        .expect("groups")
        .iter()
        .find(|group| group["id"] == "pages:Pages")
        .expect("the pages module's pages");
    assert_eq!(pages["listed"], true);
    assert!(
        pages["pages"]
            .as_array()
            .expect("pages")
            .iter()
            .any(|page| page["id"] == format!("pages:page:{}", about.id) && page["path"] == "/pages/about")
    );
    assert!(groups.as_array().expect("groups").iter().any(|group| group["id"] == "contact:Contact"));

    app.put("/admin/sitemap")
        .acting_as(&manager)
        .json(json!({
            "left_out": [format!("pages:page:{}", about.id), format!("pages:page:{}", about.id)],
            "groups_left_out": ["pages:Posts", "contact:Contact"],
            "extra": ["/landing", "/landing", " /promo?campaign=spring "],
        }))
        .await
        .assert_redirect();

    let xml = sitemap(&app).await;
    assert!(!xml.contains("/pages/about<"), "{xml}");
    assert!(xml.contains(&format!("/pages/{}</loc>", team.slug)));
    assert!(!xml.contains("/blog/launch"));
    assert!(!xml.contains("/contact<"));
    assert!(xml.contains(&format!("<loc>{}/landing</loc>", base())));
    assert!(xml.contains(&format!("<loc>{}/promo?campaign=spring</loc>", base())));
    assert_eq!(xml.matches("/landing</loc>").count(), 1);

    // A new post stays out with its group; a new page is listed without anyone choosing it.
    create!(Page::factory().post().published() { slug: "second", title: "Second" }).await?;
    create!(Page::factory().published() { slug: "fresh", title: "Fresh" }).await?;
    let xml = sitemap(&app).await;
    assert!(!xml.contains("/blog/second"));
    assert!(xml.contains("/pages/fresh</loc>"));

    // A page left out keeps its choice under a new address.
    app.get("/admin/sitemap")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("choices.leftOut", json!([format!("pages:page:{}", about.id)]))
        .equals("choices.extra", json!(["/landing", "/promo?campaign=spring"]));

    let entry = app::models::AuditLog::query()
        .filter(app::models::AuditLog::event.eq("sitemap.updated"))
        .first()
        .await?
        .expect("the change is in the audit log");
    assert_eq!(entry.actor_id, Some(manager.id));

    Ok(())
}

#[laravel::test]
async fn sitemap_5_only_addresses_on_the_site_can_be_added(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;

    for address in ["https://elsewhere.example/page", "//elsewhere.example", "about", "/two words", "/a\\b"] {
        app.put("/admin/sitemap")
            .acting_as(&manager)
            .json(json!({ "extra": [address] }))
            .await
            .assert_invalid(&["extra"]);
    }
    let too_many: Vec<String> = (0..1001).map(|n| format!("/page-{n}")).collect();
    app.put("/admin/sitemap")
        .acting_as(&manager)
        .json(json!({ "extra": too_many }))
        .await
        .assert_invalid(&["extra"]);
    assert!(!sitemap(&app).await.contains("elsewhere"));

    Ok(())
}

#[laravel::test]
async fn sitemap_6_choosing_needs_the_modules_permission(app: Application) -> laravel::Result<()> {
    let manager = manager().await?;
    // Staff, but without `sitemap.manage` until a role grants it.
    let editor = editor().await?;
    let customer = User::factory().create().await?;

    app.get("/admin/sitemap")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/sitemap/Index");
    app.get("/admin/sitemap").await.assert_redirect_to("/login");
    app.get("/admin/sitemap").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/sitemap").acting_as(&customer).await.assert_forbidden();
    app.put("/admin/sitemap")
        .acting_as(&editor)
        .json(json!({ "extra": ["/landing"] }))
        .await
        .assert_forbidden();
    assert!(!sitemap(&app).await.contains("/landing"));

    Ok(())
}

#[laravel::test]
async fn sitemap_7_each_site_has_its_own_choices(app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    let manager = manager().await?;

    app.put("/admin/sitemap")
        .acting_as(&manager)
        .with_session(json!({ "admin_site": shop.id }))
        .json(json!({ "extra": ["/sale"], "groups_left_out": ["contact:Contact"] }))
        .await
        .assert_redirect();

    let shop_xml = app.get("/sitemap.xml").header("host", "shop.test").await.assert_ok().text();
    assert!(shop_xml.contains("/sale</loc>"), "{shop_xml}");
    assert!(!shop_xml.contains("/contact<"));
    let main_xml = sitemap(&app).await;
    assert!(!main_xml.contains("/sale"));
    assert!(main_xml.contains("/contact</loc>"));

    Ok(())
}

/// Assistants read and change the choices through the same checks as the screen.
#[laravel::test]
async fn sitemap_9_assistants_read_and_choose_with_the_permission(app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let about = create!(Page::factory().published() { slug: "about", title: "About us" }).await?;
    let page_id = format!("pages:page:{}", about.id);

    let staff = staff_with(&["admin.access"]).await?;
    assert!(app::tools::call(&staff, &config, false, "sitemap_pages", json!({})).await.is_err());

    let manager = manager().await?;
    let read = app::tools::call(&manager, &config, false, "sitemap_pages", json!({}))
        .await
        .unwrap();
    let pages = read["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .find(|group| group["id"] == "pages:Pages")
        .expect("the pages module's pages");
    assert!(pages["pages"].as_array().expect("pages").iter().any(|page| page["id"] == page_id));

    let refused = app::tools::call(
        &manager,
        &config,
        true,
        "sitemap_choose",
        json!({ "add_addresses": ["https://elsewhere.example/"] }),
    )
    .await
    .unwrap_err();
    assert!(refused.contains("extra"), "{refused}");

    app::tools::call(
        &manager,
        &config,
        true,
        "sitemap_choose",
        json!({ "leave_out_pages": [page_id], "leave_out_groups": ["contact:Contact"], "add_addresses": ["/landing"] }),
    )
    .await
    .unwrap();
    let xml = sitemap(&app).await;
    assert!(!xml.contains("/pages/about<") && !xml.contains("/contact<") && xml.contains("/landing</loc>"), "{xml}");

    // Each call changes only what it names.
    app::tools::call(
        &manager,
        &config,
        true,
        "sitemap_choose",
        json!({ "list_groups": ["contact:Contact"], "remove_addresses": ["/landing"] }),
    )
    .await
    .unwrap();
    let xml = sitemap(&app).await;
    assert!(!xml.contains("/pages/about<") && xml.contains("/contact</loc>") && !xml.contains("/landing"), "{xml}");

    Ok(())
}

#[laravel::test(app = sitemap_off)]
async fn sitemap_8_switched_off_there_is_no_sitemap(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;

    app.get("/sitemap.xml").await.assert_not_found();
    app.get("/admin/sitemap").acting_as(&admin).await.assert_not_found();
    let robots = app.get("/robots.txt").await.assert_ok().text();
    assert!(!robots.contains("Sitemap:"), "{robots}");

    Ok(())
}

fn sitemap_off() -> Application {
    with_module("sitemap", false).create()
}
