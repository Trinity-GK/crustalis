//! The site's main and footer menus: who may edit them, what visitors see, and which links are allowed.

use app::models::{Site, User};
use cms_module_pages::models::Page;
use app::modules::menus::models::MenuItem;
use app::testing::with_module;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

/// Shaped the way the editor sends it: every field present, unused ones empty.
fn page_link(page: &Page, label: &str) -> serde_json::Value {
    json!({ "menu": "main", "label": label, "labels": { "ja": "" }, "page_id": page.id, "url": "", "new_tab": false })
}

fn url_link(menu: &str, label: &str, url: &str) -> serde_json::Value {
    json!({ "menu": menu, "label": label, "labels": { "ja": "" }, "page_id": null, "url": url, "new_tab": true })
}

async fn item(label: &str) -> laravel::Result<MenuItem> {
    Ok(MenuItem::first_where(MenuItem::label.eq(label)).await?.unwrap())
}

#[laravel::test]
async fn menu_1_only_roles_with_menus_manage_edit_menus(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.get("/admin/menus")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Menus");
    app.get("/admin/menus").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/menus").acting_as(&customer).await.assert_forbidden();
    app.post("/admin/menus")
        .acting_as(&editor)
        .json(url_link("main", "Blog", "/blog"))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn menu_2_visitors_see_the_menus_in_their_language(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let about = create!(Page::factory().published() { slug: "about", title: "About" }).await?;
    let draft = create!(Page::factory() { slug: "soon" }).await?;

    app.post("/admin/menus")
        .acting_as(&admin)
        .json(page_link(&about, "About us"))
        .await
        .assert_redirect();
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(page_link(&draft, "Coming soon"))
        .await
        .assert_redirect();
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(url_link("footer", "GitHub", "https://github.com/example"))
        .await
        .assert_redirect();

    // A Japanese label and a Japanese version of the page.
    let about_item = item("About us").await?;
    app.put(format!("/admin/menus/{}", about_item.id))
        .acting_as(&admin)
        .json(json!({ "menu": "main", "label": "About us", "labels": { "ja": "会社概要" }, "page_id": about.id }))
        .await
        .assert_redirect();
    app.put(format!("/admin/pages/{}/translations/ja", about.id))
        .acting_as(&admin)
        .form([
            ("title", "会社概要"),
            ("slug", "kaisha"),
            ("excerpt", ""),
            ("body", "本文"),
        ])
        .await
        .assert_redirect();

    app.get("/")
        .header("accept-language", "en")
        .await
        .assert_inertia()
        // The draft is left out until it's published.
        .has_count("modules.menus.main", 1)
        .equals(
            "modules.menus.main.0",
            json!({ "label": "About us", "url": "/pages/about", "external": false, "newTab": false, "icon": null, "children": [] }),
        )
        .equals(
            "modules.menus.footer.0",
            json!({ "label": "GitHub", "url": "https://github.com/example", "external": true, "newTab": true, "icon": null, "children": [] }),
        );

    app.get("/")
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .equals("modules.menus.main.0.label", "会社概要")
        .equals("modules.menus.main.0.url", "/ja/pages/kaisha");

    Ok(())
}

#[laravel::test]
async fn menu_2_page_links_follow_renames_and_publishing(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let page = create!(Page::factory().published() { slug: "pricing", title: "Pricing" }).await?;

    app.post("/admin/menus")
        .acting_as(&admin)
        .json(page_link(&page, "Pricing"))
        .await
        .assert_redirect();

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&admin)
        .json(json!({ "title": "Plans", "slug": "plans", "excerpt": "", "body": page.body, "status": "published" }))
        .await
        .assert_redirect();
    app.get("/")
        .await
        .assert_inertia()
        .equals("modules.menus.main.0.url", "/pages/plans");

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&admin)
        .json(json!({ "title": "Plans", "slug": "plans", "excerpt": "", "body": page.body, "status": "draft" }))
        .await
        .assert_redirect();
    app.get("/").await.assert_inertia().has_count("modules.menus.main", 0);

    Ok(())
}

#[laravel::test]
async fn menu_2_items_can_be_reordered_and_removed(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    for (label, url) in [("One", "/one"), ("Two", "/two"), ("Three", "/three")] {
        app.post("/admin/menus")
            .acting_as(&admin)
            .json(url_link("main", label, url))
            .await
            .assert_redirect();
    }

    let three = item("Three").await?;
    app.put(format!("/admin/menus/{}/position", three.id))
        .acting_as(&admin)
        .json(json!({ "direction": "up" }))
        .await
        .assert_redirect();
    app.delete(format!("/admin/menus/{}", item("One").await?.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.get("/")
        .await
        .assert_inertia()
        .has_count("modules.menus.main", 2)
        .equals("modules.menus.main.0.label", "Three")
        .equals("modules.menus.main.1.label", "Two");

    app.assert_database_has("audit_logs", json!({ "event": "menu.reordered", "actor_id": admin.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn menu_3_only_safe_links_are_accepted(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let trashed = create!(Page::factory().trashed() { slug: "gone" }).await?;

    for url in [
        "javascript:alert(document.cookie)",
        "//evil.example",
        "data:text/html,hi",
        "about",
    ] {
        app.post("/admin/menus")
            .acting_as(&admin)
            .json(url_link("main", "Bad", url))
            .await
            .assert_invalid(&["url"]);
    }
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(page_link(&trashed, "Gone"))
        .await
        .assert_invalid(&["page_id"]);
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(json!({ "menu": "sidebar", "label": "", "url": "/x" }))
        .await
        .assert_invalid(&["menu", "label"]);

    assert_eq!(MenuItem::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn menu_3_the_admin_panel_gets_no_menus(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("modules.menus", json!({ "enabled": true }));

    Ok(())
}

#[laravel::test]
async fn menu_4_links_can_open_a_submenu(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.post("/admin/menus")
        .acting_as(&admin)
        .json(url_link("main", "Company", "/company"))
        .await
        .assert_redirect();
    let company = item("Company").await?;

    let mut child = url_link("main", "Jobs", "/jobs");
    child["parent_id"] = json!(company.id);
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(child)
        .await
        .assert_redirect();
    let jobs = item("Jobs").await?;

    app.get("/")
        .await
        .assert_inertia()
        .has_count("modules.menus.main", 1)
        .equals("modules.menus.main.0.children.0.label", "Jobs");

    // One level deep: nothing goes under a submenu item, and an item with a submenu stays on top.
    let mut deeper = url_link("main", "Deeper", "/deeper");
    deeper["parent_id"] = json!(jobs.id);
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(deeper)
        .await
        .assert_invalid(&["parent_id"]);

    let mut footer = url_link("footer", "Elsewhere", "/x");
    footer["parent_id"] = json!(company.id);
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(footer)
        .await
        .assert_invalid(&["parent_id"]);

    let other = {
        app.post("/admin/menus")
            .acting_as(&admin)
            .json(url_link("main", "Other", "/other"))
            .await
            .assert_redirect();
        item("Other").await?
    };
    let mut nested_parent = url_link("main", "Company", "/company");
    nested_parent["parent_id"] = json!(other.id);
    app.put(format!("/admin/menus/{}", company.id))
        .acting_as(&admin)
        .json(nested_parent)
        .await
        .assert_invalid(&["parent_id"]);

    // Removing the parent removes its submenu.
    app.delete(format!("/admin/menus/{}", company.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(MenuItem::find(jobs.id).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn menu_5_links_can_have_an_icon_from_the_list(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    let mut link = url_link("main", "Contact", "/contact");
    link["icon"] = json!("lucide:not-an-icon");
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(&link)
        .await
        .assert_invalid(&["icon"]);
    link["icon"] = json!("<svg onload=alert(1)>");
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(&link)
        .await
        .assert_invalid(&["icon"]);
    assert_eq!(MenuItem::query().count().await?, 0);

    link["icon"] = json!("lucide:mail");
    app.post("/admin/menus")
        .acting_as(&admin)
        .json(&link)
        .await
        .assert_redirect();
    let contact = item("Contact").await?;
    assert_eq!(contact.icon.as_deref(), Some("lucide:mail"));

    app.get("/admin/menus")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("items.0.icon", "lucide:mail")
        .satisfies("icons", |icons: Vec<String>| icons.contains(&"lucide:mail".to_owned()));
    app.get("/")
        .await
        .assert_inertia()
        .equals("modules.menus.main.0.icon", "lucide:mail");

    // Leaving it empty takes the icon off.
    link["icon"] = json!("");
    app.put(format!("/admin/menus/{}", contact.id))
        .acting_as(&admin)
        .json(&link)
        .await
        .assert_redirect();
    assert_eq!(item("Contact").await?.icon, None);
    app.get("/")
        .await
        .assert_inertia()
        .equals("modules.menus.main.0.icon", json!(null));

    Ok(())
}

#[laravel::test]
async fn menu_6_menus_belong_to_their_site(app: Application) -> laravel::Result<()> {
    let shop = create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    let admin = admin().await?;
    let link = |label: &str| json!({ "menu": "main", "label": label, "labels": {}, "page_id": null, "url": "/blog", "new_tab": false });

    app.post("/admin/menus")
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(link("Shop link"))
        .await
        .assert_redirect();
    let item = MenuItem::query()
        .filter(MenuItem::label.eq("Shop link"))
        .first()
        .await?
        .unwrap();
    assert_eq!(item.site_id, shop.id);

    app.get("/")
        .header("host", "shop.test")
        .await
        .assert_inertia()
        .satisfies("modules.menus.main", |main: serde_json::Value| {
            main.to_string().contains("Shop link")
        });
    app.get("/")
        .await
        .assert_inertia()
        .satisfies("modules.menus.main", |main: serde_json::Value| {
            !main.to_string().contains("Shop link")
        });

    // From the default site, the shop's link can't be changed or deleted by its ID.
    app.put(format!("/admin/menus/{}", item.id))
        .acting_as(&admin)
        .json(link("Hijacked"))
        .await
        .assert_not_found();
    app.delete(format!("/admin/menus/{}", item.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    assert_eq!(MenuItem::query().find_or_fail(item.id).await?.label, "Shop link");

    Ok(())
}

#[laravel::test(app = menus_off)]
async fn menu_7_switched_off_the_site_shows_no_menus(app: Application) -> laravel::Result<()> {
    create!(MenuItem { menu: "main", label: "Shop", url: "/shop" }).await?;
    let admin = admin().await?;

    app.get("/")
        .await
        .assert_inertia()
        .satisfies("modules", |modules: serde_json::Value| modules.get("menus").is_none());
    app.get("/admin/menus").acting_as(&admin).await.assert_not_found();

    Ok(())
}

fn menus_off() -> Application {
    with_module("menus", false).create()
}

/// The assistant adds and removes links through the editor's checks.
#[laravel::test]
async fn menu_tools_add_and_remove_links(_app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let config = laravel::config();
    let page = create!(Page::factory().published() { slug: "pricing" }).await?;
    let call = |name: &'static str, args: serde_json::Value| {
        let (admin, config) = (admin.clone(), config.clone());
        async move { app::tools::call(&admin, &config, true, name, args).await }
    };

    let added = call("menus_add_item", json!({ "menu": "main", "label": "Pricing", "page_id": page.id }))
        .await
        .unwrap();
    let parent = added["added"]["id"].clone();
    call(
        "menus_add_item",
        json!({ "menu": "main", "label": "Docs", "url": "https://docs.example.com", "parent_id": parent }),
    )
    .await
    .unwrap();

    let refused = call("menus_add_item", json!({ "menu": "main", "label": "Bad", "url": "javascript:alert(1)" }))
        .await
        .unwrap_err();
    assert!(refused.starts_with("That wasn't saved. url:"), "{refused}");
    let refused = call("menus_add_item", json!({ "menu": "sidebar", "label": "Nope", "url": "/x" }))
        .await
        .unwrap_err();
    assert!(refused.contains("menu:"), "{refused}");

    let menus = call("menus_get", json!({})).await.unwrap();
    assert_eq!(menus["main"][1]["parent_id"], parent);

    call("menus_remove_item", json!({ "id": parent })).await.unwrap();
    assert_eq!(MenuItem::query().count().await?, 0, "its submenu goes with it");

    Ok(())
}

/// Upgrading to 2.0: the menus module's migrations that took over parts of the kernel's
/// (`add_page_hierarchy`, `create_sites_table`) do nothing where those already ran.
#[laravel::test]
async fn menu_8_migrations_taken_from_the_kernel_skip_what_an_older_install_has(
    app: Application,
) -> laravel::Result<()> {
    use laravel::db::{self, col};

    let taken = ["2026_12_10_000000_add_submenus", "2026_12_16_000002_menus_per_site"];
    db::table("migrations").filter(col("migration").is_in(taken)).delete().await?;

    app.command("migrate").await.assert_successful();

    let ran: Vec<String> = db::table("migrations")
        .filter(col("migration").is_in(taken))
        .pluck("migration")
        .await?;
    assert_eq!(ran.len(), taken.len(), "ran: {ran:?}");

    Ok(())
}
