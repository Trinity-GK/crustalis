//! Several sites from one installation (docs/multi-site.md): host resolution, and isolation that
//! holds even when a request names another site's rows directly.

use app::models::{MenuItem, Page, Site, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const SHOP: &str = "shop.test";

async fn shop() -> laravel::Result<Site> {
    create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await
}

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

#[laravel::test]
async fn site_1_existing_content_belongs_to_the_default_site(_app: Application) -> laravel::Result<()> {
    let default = Site::find_or_fail(1u64).await?;
    let page = Page::factory().create().await?;

    assert_eq!(default.key, "default");
    assert_eq!(page.site_id, 1);

    Ok(())
}

#[laravel::test]
async fn site_2_the_host_name_picks_the_site(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    create!(Page::factory().published() { slug: "shop-only", title: "Shop only", site_id: shop.id }).await?;
    create!(Page::factory().published() { slug: "main-only", title: "Main only" }).await?;

    app.get("/pages/shop-only").header("host", SHOP).await.assert_ok();
    app.get("/pages/main-only")
        .header("host", SHOP)
        .await
        .assert_not_found();
    app.get("/pages/main-only").await.assert_ok();
    app.get("/pages/shop-only").await.assert_not_found();
    // A host no site lists is the default site: a single-site installation needs no setup.
    app.get("/pages/main-only")
        .header("host", "anything.example")
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn site_3_the_admin_cannot_reach_another_sites_pages_by_id(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let admin = admin().await?;
    let page = create!(Page::factory() { slug: "shop-page", title: "Shop page", site_id: shop.id }).await?;
    let edits = json!({ "title": "Hijacked", "slug": "shop-page", "excerpt": "", "body": "x", "status": "draft" });

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&admin)
        .json(edits.clone())
        .await
        .assert_not_found();
    app.delete(format!("/admin/pages/{}", page.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.post(format!("/admin/pages/{}/lock", page.id))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_not_found();
    app.post(format!("/admin/pages/{}/copies", page.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get(format!("/admin/content/page/{}/edit", page.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get("/admin/pages")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("pages.data", |pages: Vec<serde_json::Value>| {
            pages.iter().all(|p| p["id"] != page.id)
        });

    let unchanged = Page::find_or_fail(page.id).await?;
    assert_eq!(unchanged.title, "Shop page");
    assert!(!unchanged.is_trashed());

    // After switching to the shop, the same page opens.
    app.put("/admin/current-site")
        .acting_as(&admin)
        .json(json!({ "site": shop.id }))
        .await
        .assert_redirect();
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn site_4_pages_created_on_a_site_stay_on_it(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let admin = admin().await?;

    app.post("/admin/pages")
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(json!({ "title": "New in shop", "slug": "new-in-shop", "excerpt": "", "body": "Hi", "status": "published" }))
        .await
        .assert_redirect();

    let page = Page::on_site().filter(Page::slug.eq("new-in-shop")).first().await?;
    assert!(page.is_none(), "outside a request, queries see the default site only");
    let page = Page::query()
        .filter(Page::slug.eq("new-in-shop"))
        .first()
        .await?
        .unwrap();
    assert_eq!(page.site_id, shop.id);

    app.get("/pages/new-in-shop").header("host", SHOP).await.assert_ok();
    app.get("/pages/new-in-shop").await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn site_5_menus_belong_to_their_site(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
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
        .header("host", SHOP)
        .await
        .assert_inertia()
        .satisfies("menus.main", |main: serde_json::Value| {
            main.to_string().contains("Shop link")
        });
    app.get("/")
        .await
        .assert_inertia()
        .satisfies("menus.main", |main: serde_json::Value| {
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

#[laravel::test]
async fn site_6_settings_belong_to_their_site(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let admin = admin().await?;

    app.put("/admin/settings")
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id, "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } }))
        .json(json!({ "site_name": "The Shop" }))
        .await
        .assert_redirect();

    app.get("/")
        .header("host", SHOP)
        .await
        .assert_inertia()
        .equals("appName", "The Shop");
    app.get("/")
        .await
        .assert_inertia()
        .satisfies("appName", |name: String| name != "The Shop");

    Ok(())
}

#[laravel::test]
async fn site_7_the_api_serves_the_site_of_its_host(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let user = User::factory().create().await?;
    create!(Page::factory().published() { slug: "shop-api", title: "Shop API", site_id: shop.id }).await?;
    create!(Page::factory().published() { slug: "main-api", title: "Main API" }).await?;

    let created = app
        .post("/settings/api-tokens")
        .acting_as(&user)
        .with_session(app::testing::sudo())
        .form([("name", "CLI"), ("abilities[]", "pages:read")])
        .await;
    let token = created
        .session("api_token_created")
        .and_then(|t| t.as_str().map(str::to_owned))
        .unwrap();

    let titles = |response: &laravel::testing::TestResponse| -> Vec<String> {
        response.json()["data"]
            .as_array()
            .or(response.json().as_array())
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|page| page["title"].as_str().unwrap_or_default().to_owned())
            .collect()
    };

    let shop_pages = app
        .get("/api/pages")
        .header("host", SHOP)
        .header("authorization", format!("Bearer {token}"))
        .await;
    shop_pages.assert_ok();
    assert_eq!(titles(&shop_pages), ["Shop API"]);

    let main_pages = app
        .get("/api/pages")
        .header("authorization", format!("Bearer {token}"))
        .await;
    assert_eq!(titles(&main_pages), ["Main API"]);

    Ok(())
}

#[laravel::test]
async fn site_8_only_admins_switch_sites(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.put("/admin/current-site")
        .acting_as(&editor)
        .json(json!({ "site": shop.id }))
        .await
        .assert_forbidden();
    app.put("/admin/current-site")
        .acting_as(&admin().await?)
        .json(json!({ "site": 999 }))
        .await
        .assert_not_found();

    Ok(())
}

/// Isolation relies on every content query starting from `on_site()`. A query built any other way
/// outside the models would skip it.
#[test]
fn site_9_content_is_only_queried_through_on_site() {
    let mut patterns: Vec<String> = ["Page", "MenuItem"]
        .iter()
        .flat_map(|model| {
            ["query()", "find(", "find_or_fail(", "first_where(", "all()"].map(|call| format!("{model}::{call}"))
        })
        .collect();
    patterns.extend(["pages", "menu_items", "settings"].map(|table| format!("table(\"{table}\")")));
    let allowed = [
        "src/models/page.rs",
        "src/models/menu_item.rs",
        "src/support/settings.rs",
        "src/support/page_paths.rs",
    ];

    let mut files = Vec::new();
    collect_rust_files(std::path::Path::new("src"), &mut files);
    collect_rust_files(std::path::Path::new("modules"), &mut files);

    let mut offenders = Vec::new();
    for path in files {
        let name = path.to_string_lossy().replace('\\', "/");
        // Migrations change every site's rows, like the core's in database/migrations, and module
        // tests are tests, like tests/ (neither is scanned).
        if allowed.iter().any(|allowed| name.ends_with(allowed))
            || name.contains("/database/migrations/")
            || name.contains("/tests/")
        {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for (number, line) in source.lines().enumerate() {
            if patterns.iter().any(|pattern| line.contains(pattern.as_str())) {
                offenders.push(format!("{name}:{}: {}", number + 1, line.trim()));
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "query content through on_site():
{}",
        offenders.join(
            "
"
        )
    );
}

fn collect_rust_files(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}
