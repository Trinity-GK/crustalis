//! Several sites from one installation (docs/multi-site.md): host resolution, and isolation that
//! holds even when a request names another site's rows directly.

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::models::{AuditLog, Site, SiteRole, User};
use cms_module_media::models::Media;
use cms_module_pages::models::{Page, Tag};
use app::testing::{staff_with, sudo};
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

#[cfg(module = "admin")]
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
        .assert_redirect_to("/admin");
    // Switching from a page's editor stays with the pages, on the other site.
    app.put("/admin/current-site")
        .acting_as(&admin)
        .json(json!({ "site": shop.id, "section": format!("/admin/pages/{}/edit", page.id) }))
        .await
        .assert_redirect_to("/admin/pages");
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .await
        .assert_ok();

    Ok(())
}

#[cfg(module = "admin")]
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

#[cfg(module = "admin")]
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

#[cfg(module = "admin")]
#[laravel::test]
async fn site_8_people_switch_only_to_sites_they_work_on(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;
    let main_only = User::factory().editor().with_two_factor().create().await?;
    create!(SiteRole {
        site_id: shop.id,
        user_id: main_only.id,
        role: "user"
    })
    .await?;

    // Their role everywhere covers the shop too.
    app.put("/admin/current-site")
        .acting_as(&editor)
        .json(json!({ "site": shop.id }))
        .await
        .assert_redirect();
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("sites.choices.1.name", "Shop");

    // A plain user on the shop can't work there, and isn't offered it.
    app.put("/admin/current-site")
        .acting_as(&main_only)
        .json(json!({ "site": shop.id }))
        .await
        .assert_forbidden();
    app.get("/admin")
        .acting_as(&main_only)
        .await
        .assert_inertia()
        .equals("sites", serde_json::Value::Null);

    app.put("/admin/current-site")
        .acting_as(&admin().await?)
        .json(json!({ "site": 999 }))
        .await
        .assert_not_found();

    Ok(())
}

#[cfg(all(module = "accounts", module = "admin"))]
#[laravel::test]
async fn site_10_a_role_on_one_site_replaces_their_role_there(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    // A customer everywhere, but the shop's editor.
    let shop_editor = User::factory().with_two_factor().create().await?;
    create!(SiteRole {
        site_id: shop.id,
        user_id: shop_editor.id,
        role: "editor"
    })
    .await?;
    let page = create!(Page::factory() { slug: "shop-page", title: "Shop page", site_id: shop.id }).await?;

    // They don't work on the default site, so the admin opens on the first site they do work on,
    // even when the session last chose another.
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&shop_editor)
        .with_session(json!({ "admin_site": 1 }))
        .await
        .assert_ok();
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&shop_editor)
        .await
        .assert_ok();
    // Only as much as an editor may.
    app.get("/admin/users")
        .acting_as(&shop_editor)
        .with_session(json!({ "admin_site": shop.id }))
        .await
        .assert_forbidden();
    // On the public site they're still a customer.
    assert!(!shop_editor.is_staff_on(1).await?);

    Ok(())
}

#[cfg(all(module = "accounts", module = "admin"))]
#[laravel::test]
async fn site_11_admins_set_each_persons_role_per_site(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let admin = admin().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get(format!("/admin/users/{}/edit", editor.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("siteRoles.1.site_name", "Shop")
        .equals("siteRoles.1.role", serde_json::Value::Null);

    app.put(format!("/admin/users/{}/site-roles", editor.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "roles": { shop.id.to_string(): "user", "1": null } }))
        .await
        .assert_redirect();
    assert_eq!(editor.role_on(shop.id).await?, "user");
    assert_eq!(editor.role_on(1).await?, "editor");
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "user.site_role_changed", "subject_id": editor.id }),
    )
    .await;

    // Back to their role everywhere.
    app.put(format!("/admin/users/{}/site-roles", editor.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "roles": { shop.id.to_string(): null } }))
        .await
        .assert_redirect();
    assert_eq!(editor.role_on(shop.id).await?, "editor");

    // Admins stay admins everywhere, and only admins set these.
    app.put(format!("/admin/users/{}/site-roles", editor.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "roles": { shop.id.to_string(): "admin" } }))
        .await
        .assert_invalid(&["roles"]);
    let manager = staff_with(&["admin.access", "users.manage"]).await?;
    app.put(format!("/admin/users/{}/site-roles", editor.id))
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "roles": { shop.id.to_string(): "user" } }))
        .await
        .assert_forbidden();

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn site_12_each_site_has_its_own_slugs(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let admin = admin().await?;
    let about =
        |body: &str| json!({ "title": "About", "slug": "about", "excerpt": "", "body": body, "status": "published" });

    app.post("/admin/pages")
        .acting_as(&admin)
        .json(about("Main"))
        .await
        .assert_redirect();
    app.post("/admin/pages")
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(about("Shop"))
        .await
        .assert_valid(&["slug"])
        .assert_redirect();
    // Still taken on its own site.
    app.post("/admin/pages")
        .acting_as(&admin)
        .json(about("Again"))
        .await
        .assert_invalid(&["slug"]);

    app.get("/pages/about").await.assert_ok().assert_see("Main");
    app.get("/pages/about")
        .header("host", SHOP)
        .await
        .assert_ok()
        .assert_see("Shop");

    // Translations and old addresses are per site too.
    let main_page = Page::query()
        .filter(Page::slug.eq("about") & Page::site_id.eq(1))
        .first()
        .await?
        .unwrap();
    let shop_page = Page::query()
        .filter(Page::slug.eq("about") & Page::site_id.eq(shop.id))
        .first()
        .await?
        .unwrap();
    for (page, session, text) in [(&main_page, 1, "Uber main"), (&shop_page, shop.id, "Uber shop")] {
        app.put(format!("/admin/pages/{}/translations/ja", page.id))
            .acting_as(&admin)
            .with_session(json!({ "admin_site": session }))
            .json(json!({ "title": text, "slug": "uber", "excerpt": "", "body": text }))
            .await
            .assert_valid(&["slug"])
            .assert_redirect();
    }
    app.get("/ja/pages/uber").await.assert_ok().assert_see("Uber main");
    app.get("/ja/pages/uber")
        .header("host", SHOP)
        .await
        .assert_ok()
        .assert_see("Uber shop");

    app.put(format!("/admin/pages/{}", shop_page.id))
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(json!({ "title": "About", "slug": "about-us", "excerpt": "", "body": "Shop", "status": "published" }))
        .await
        .assert_redirect();
    app.get("/pages/about")
        .header("host", SHOP)
        .await
        .assert_redirect_to("/pages/about-us");
    // The main site's page still answers at its own address.
    app.get("/pages/about").await.assert_ok().assert_see("Main");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn site_13_a_site_can_keep_its_own_media(app: Application) -> laravel::Result<()> {
    let _queue = laravel::queue::fake();
    laravel::storage::fake("public")?;
    let mut shop = shop().await?;
    laravel::model::update!(shop { shared_media: false }).await?;
    let admin = admin().await?;
    let in_shop = json!({ "admin_site": shop.id });
    let upload = |name: &'static str| laravel::http::client::Attachment::fake_image(name, 40, 20);

    // Files from before (and uploads on a site that shares) are in every site's library.
    app.post("/admin/media")
        .acting_as(&admin)
        .attach("file", upload("shared.png"))
        .await
        .assert_redirect();
    app.post("/admin/media")
        .acting_as(&admin)
        .with_session(in_shop.clone())
        .attach("file", upload("shop.png"))
        .await
        .assert_redirect();

    let shared = Media::first_where(Media::original_name.eq("shared.png"))
        .await?
        .unwrap();
    let own = Media::first_where(Media::original_name.eq("shop.png")).await?.unwrap();
    assert_eq!((shared.site_id, own.site_id), (None, Some(shop.id)));

    app.get("/admin/media-library")
        .acting_as(&admin)
        .await
        .assert_json_count_at("items", 1);
    app.get("/admin/media-library")
        .acting_as(&admin)
        .with_session(in_shop.clone())
        .await
        .assert_json_count_at("items", 2);

    // The main site can't change the shop's own file, but either may change a shared one.
    app.put(format!("/admin/media/{}", own.id))
        .acting_as(&admin)
        .json(json!({ "alt": "Taken over" }))
        .await
        .assert_not_found();
    app.put(format!("/admin/media/{}", shared.id))
        .acting_as(&admin)
        .with_session(in_shop)
        .json(json!({ "alt": "Shared alt" }))
        .await
        .assert_redirect();
    app.delete(format!("/admin/media/{}", own.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    assert!(own.fresh().await?.is_some());
    // Refused before its files are touched.
    assert!(laravel::storage::disk("public")?.exists(&own.path("thumb")).await?);

    Ok(())
}

/// Isolation relies on every content query starting from `on_site()`. A query built any other way
/// outside the models would skip it.
#[cfg(module = "admin")]
#[laravel::test]
async fn site_15_tags_and_the_audit_log_belong_to_their_site(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let admin = admin().await?;
    let page = |title: &str, slug: &str| json!({ "title": title, "slug": slug, "excerpt": "", "body": "Hi", "status": "published", "tags": ["News"] });

    app.post("/admin/pages")
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(page("Shop news", "shop-news"))
        .await
        .assert_redirect();
    app.post("/admin/pages")
        .acting_as(&admin)
        .json(page("Main news", "main-news"))
        .await
        .assert_redirect();

    // One "News" tag on each site, each listing only its own site's pages.
    let tags = Tag::query().filter(Tag::slug.eq("news")).get().await?;
    let mut sites: Vec<u64> = tags.iter().map(|tag| tag.site_id).collect();
    sites.sort_unstable();
    assert_eq!(sites, [1, shop.id]);
    app.get("/tags/news")
        .header("host", SHOP)
        .await
        .assert_inertia()
        .has_count("pages", 1)
        .equals("pages.0.title", "Shop news");

    let shop_entries = AuditLog::query().filter(AuditLog::site_id.eq(shop.id)).count().await?;
    assert!(shop_entries > 0, "the shop's page creation was logged on the shop");
    app.get("/admin/audit")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("logs.data", |logs: Vec<serde_json::Value>| {
            !logs.is_empty() && logs.iter().all(|log| !log.to_string().contains("Shop news"))
        });

    Ok(())
}

#[laravel::test]
async fn site_17_scheduled_tasks_run_on_every_site(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let long_ago = laravel::now().minus(40.days()).timestamp();
    create!(Page::factory() { slug: "old-shop-trash", site_id: shop.id, deleted_at: Some(long_ago) }).await?;
    let later = laravel::now().plus(1.hours()).timestamp();
    create!(Page::factory().published() { title: "Shop launch", slug: "shop-launch", site_id: shop.id, published_at: later })
        .await?;

    // The shop's trash is emptied too, not only the default site's.
    app.command("pages:prune").await.assert_successful();
    let left = Page::query().filter(Page::slug.eq("old-shop-trash")).count().await?;
    assert_eq!(left, 0);

    // A scheduled page on the shop refreshes the shop's cached home page when it goes live.
    app.get("/")
        .header("host", SHOP)
        .await
        .assert_inertia()
        .equals("pages", json!([]));
    app.command("pages:publish-scheduled").await.assert_successful();
    app.travel(3.hours());
    app.command("pages:publish-scheduled").await.assert_successful();
    app.get("/")
        .header("host", SHOP)
        .await
        .assert_inertia()
        .equals("pages.0.title", "Shop launch");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn site_19_admins_add_and_change_sites(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let site = json!({
        "name": "Shop",
        "key": "shop",
        "hosts": "Shop.test\nwww.shop.test",
        "shared_media": false,
        "locales": ["ja"],
        "default_locale": "ja",
    });

    app.post("/admin/sites")
        .acting_as(&admin)
        .with_session(sudo())
        .json(site.clone())
        .await
        .assert_redirect();
    let shop = Site::query()
        .filter(Site::key.eq("shop"))
        .first()
        .await?
        .expect("the shop was added");
    assert_eq!(shop.host_names(), ["shop.test", "www.shop.test"]);
    assert_eq!(shop.languages(), (vec!["ja".to_owned()], Some("ja".to_owned())));
    assert!(!shop.shared_media);
    app.assert_database_has("audit_logs", json!({ "event": "site.created", "subject_id": shop.id }))
        .await;

    // The new site answers on its host names straight away.
    app.get("/")
        .header("host", "www.shop.test")
        .await
        .assert_inertia()
        .equals("locale", "ja");

    // Host names are one site's only, keys are unique, and languages come from the app's.
    for (field, value) in [
        ("hosts", json!("shop.test")),
        ("hosts", json!("https://other.test/")),
        ("hosts", json!("other.test:8000")),
        ("key", json!("shop")),
        ("locales", json!(["xx"])),
        ("default_locale", json!("en")),
    ] {
        let mut other = json!({ "name": "Other", "key": "other", "hosts": "other.test", "locales": ["ja"] });
        other[field] = value;
        app.post("/admin/sites")
            .acting_as(&admin)
            .with_session(sudo())
            .json(other)
            .await
            .assert_invalid(&[field]);
    }

    // Saving a site keeps its own host names.
    app.put(format!("/admin/sites/{}", shop.id))
        .acting_as(&admin)
        .with_session(sudo())
        .json(json!({ "name": "Shop JP", "key": "shop", "hosts": "shop.test", "locales": [], "default_locale": null }))
        .await
        .assert_redirect();
    let shop = Site::find_or_fail(shop.id).await?;
    assert_eq!(shop.name, "Shop JP");
    assert_eq!(shop.languages(), (vec![], None));

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn site_20_only_admins_manage_sites(app: Application) -> laravel::Result<()> {
    let manager = staff_with(&["admin.access", "settings.manage", "system.manage"]).await?;

    app.get("/admin/sites").acting_as(&manager).await.assert_forbidden();
    app.post("/admin/sites")
        .acting_as(&manager)
        .with_session(sudo())
        .json(json!({ "name": "Shop", "key": "shop", "hosts": "shop.test" }))
        .await
        .assert_forbidden();
    app.get("/admin/sites").acting_as(&admin().await?).await.assert_ok();

    Ok(())
}

/// A role given for one site reaches only that site: not the mail provider, backups and roles
/// every site shares, nor accounts with power on another site.
#[cfg(all(module = "accounts", module = "admin"))]
#[laravel::test]
async fn site_21_a_role_on_one_site_reaches_no_further(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let everything = staff_with(&[
        "admin.access",
        "users.manage",
        "roles.manage",
        "settings.manage",
        "system.manage",
        "email.manage",
    ])
    .await?;
    // A customer everywhere, and the shop's manager.
    let manager = User::factory().with_two_factor().create().await?;
    create!(SiteRole {
        site_id: shop.id,
        user_id: manager.id,
        role: &everything.role
    })
    .await?;
    // A customer everywhere, and the main site's editor.
    let main_editor = User::factory().with_two_factor().create().await?;
    create!(SiteRole {
        site_id: 1u64,
        user_id: main_editor.id,
        role: "editor"
    })
    .await?;
    let customer = User::factory().create().await?;
    let on_shop = json!({ "admin_site": shop.id, "auth": sudo()["auth"] });

    app.get("/admin/users")
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .await
        .assert_ok();
    app.get("/admin/settings/email")
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .await
        .assert_forbidden();
    app.get("/admin/system")
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .await
        .assert_forbidden();
    app.post("/admin/system/backups")
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .await
        .assert_forbidden();
    if app::modules::is_installed("email") {
        app.put("/admin/email/bounces")
            .acting_as(&manager)
            .with_session(on_shop.clone())
            .json(json!({ "mailbox_port": 993 }))
            .await
            .assert_forbidden();
    }
    // The sidebar leaves out what they can't open.
    app.get("/admin/users")
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .await
        .assert_inertia()
        .equals("auth.can.manageSettings", true)
        .equals("auth.can.manageMailDelivery", false)
        .equals("auth.can.manageSystem", false);

    // Someone's role everywhere is theirs on every site.
    app.post("/admin/users")
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .json(json!({ "name": "Sock", "email": "sock@example.test", "password": "A-long-Password-1", "password_confirmation": "A-long-Password-1", "role": everything.role }))
        .await
        .assert_invalid(&["role"]);
    app.put(format!("/admin/users/{}", customer.id))
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .json(json!({ "name": customer.name, "email": customer.email, "role": everything.role, "suspended": false }))
        .await
        .assert_invalid(&["role"]);
    // Their customers are theirs to look after; the main site's editor isn't.
    app.put(format!("/admin/users/{}", customer.id))
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .json(json!({ "name": "Renamed", "email": customer.email, "role": "user", "suspended": false }))
        .await
        .assert_redirect();
    app.put(format!("/admin/users/{}", main_editor.id))
        .acting_as(&manager)
        .with_session(on_shop.clone())
        .json(json!({ "name": main_editor.name, "email": "taken@example.test", "role": "user", "suspended": false }))
        .await
        .assert_forbidden();

    // Roles apply on every site.
    let role = app::models::Role::first_where(app::models::Role::key.eq(&everything.role))
        .await?
        .unwrap();
    app.delete(format!("/admin/roles/{}", role.id))
        .acting_as(&manager)
        .with_session(on_shop)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn site_18_a_site_offers_its_own_languages(app: Application) -> laravel::Result<()> {
    let mut shop = shop().await?;
    laravel::model::update!(shop {
        locales: Some("ja".to_owned()),
        default_locale: Some("ja".to_owned())
    })
    .await?;

    // The shop is Japanese only, whatever the browser asks for; the main site keeps both.
    app.get("/")
        .header("host", SHOP)
        .header("accept-language", "en")
        .await
        .assert_inertia()
        .equals("locales", json!(["ja"]))
        .equals("locale", "ja");
    app.get("/")
        .header("accept-language", "en")
        .await
        .assert_inertia()
        .equals("locales", json!(["en", "ja"]))
        .equals("locale", "en");

    app.put("/locale")
        .header("host", SHOP)
        .json(json!({ "locale": "en" }))
        .await
        .assert_invalid(&["locale"]);

    Ok(())
}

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
        // A new translation takes its page's site, whichever site that is.
        "src/models/page_translation.rs",
        // Finds the site a row named in the URL belongs to, which is how other sites' rows are refused.
        "src/support/sites.rs",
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

/// Outside development and tests, a request for a host that isn't the installation's own is
/// refused (`sites::is_own_host`): links built from the request would otherwise point at whatever
/// `Host` it claimed.
#[laravel::test]
async fn site_22_only_the_installations_own_hosts_are_served(_app: Application) -> laravel::Result<()> {
    create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    let own = url::Url::parse(&laravel::config().app.url)?
        .host_str()
        .unwrap()
        .to_owned();

    assert!(app::support::sites::is_own_host(&own).await?);
    assert!(app::support::sites::is_own_host(&format!("{own}:443")).await?);
    assert!(app::support::sites::is_own_host("shop.test").await?);
    assert!(!app::support::sites::is_own_host("evil.example").await?);

    Ok(())
}

/// A site's absolute links are on its own address, not the default site's: canonical links (the
/// shared `links.site`), the sitemap, robots.txt and feeds.
#[laravel::test(app = with_site_url)]
async fn site_23_absolute_links_are_on_the_sites_own_address(app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    create!(Page::factory().published() { slug: "shop-only", title: "Shop only", site_id: shop.id }).await?;
    create!(Page::factory().published() { slug: "main-only", title: "Main only" }).await?;

    let page = app.get("/pages/shop-only").header("host", SHOP).await;
    assert_eq!(page.assert_inertia().prop("links").expect("links")["site"], "https://shop.test");
    let main = app.get("/pages/main-only").await;
    assert_eq!(main.assert_inertia().prop("links").expect("links")["site"], "https://www.example.test");

    #[cfg(module = "sitemap")]
    {
        let sitemap = app.get("/sitemap.xml").header("host", SHOP).await.assert_ok().text();
        assert!(sitemap.contains("https://shop.test/pages/shop-only"), "{sitemap}");
        assert!(!sitemap.contains("www.example.test"), "{sitemap}");
    }
    #[cfg(module = "seo")]
    {
        let robots = app.get("/robots.txt").header("host", SHOP).await.assert_ok().text();
        assert!(!robots.contains("www.example.test"), "{robots}");
    }
    #[cfg(module = "feeds")]
    {
        let feed = app.get("/feed.xml").header("host", SHOP).await.assert_ok().text();
        assert!(feed.contains("https://shop.test/pages/shop-only"), "{feed}");
        assert!(!feed.contains("www.example.test"), "{feed}");
    }

    Ok(())
}

/// Commands that loop over the sites (reminders, digests) build each site's links on its address.
#[laravel::test(app = with_site_url)]
async fn site_24_commands_build_links_on_each_sites_address(_app: Application) -> laravel::Result<()> {
    let shop = shop().await?;
    let mut bases = Vec::new();
    for site in app::support::sites::ids().await? {
        app::support::sites::enter(site);
        bases.push(app::support::seo::site_base());
    }
    app::support::sites::leave();

    assert_eq!(bases, ["https://www.example.test", "https://shop.test"]);
    assert_eq!(app::support::sites::url_of(shop.id).await?, "https://shop.test");

    Ok(())
}

/// Emails sent for a site carry its name and address in their header, and their links into the
/// admin name the site, so staff working on another one land on the right row rather than a 404.
#[cfg(all(module = "contact", module = "admin"))]
#[laravel::test(app = with_site_url)]
async fn site_25_emails_for_a_site_name_it_and_open_it_in_the_admin(app: Application) -> laravel::Result<()> {
    use app::modules::contact::mail::ContactMessageEmail;
    use app::modules::contact::models::ContactMessage;

    let mail = laravel::mail::fake();
    let shop = shop().await?;
    app::support::sites::enter(shop.id);
    app::support::settings::put("site_name", "Shop front").await?;
    app::support::settings::put("contact_email", "team@shop.test").await?;
    app::support::sites::leave();

    let issued = laravel::now().timestamp().as_second() - 10;
    let token = laravel::crypt::encrypt_string(&issued.to_string())?;
    app.post("/contact")
        .header("host", SHOP)
        .json(json!({ "name": "Ada\r\nLovelace", "email": "ada@example.com", "message": "A question about my order.", "website": "", "form_token": token }))
        .await
        .assert_redirect();

    let message = ContactMessage::query().first().await?.expect("the message was kept");
    app::support::sites::enter(shop.id);
    let link = app::support::sites::admin_link(&format!("/admin/messages/{}", message.id)).await?;
    app::support::sites::leave();
    assert!(link.ends_with(&format!("/admin/messages/{}?site={}", message.id, shop.id)), "{link}");
    mail.assert_queued_where::<ContactMessageEmail>(|email| {
        let html = email.html().unwrap_or_default();
        email.has_to("team@shop.test")
            && email.subject() == "New message from Ada Lovelace"
            && email.mailable().inbox_url == link
            && html.contains(r#"href="https://shop.test""#)
            && html.contains("Shop front")
            && !html.contains(r#"href="https://www.example.test""#)
    });

    // Someone who reads messages everywhere, last working on the main site, follows the link to the
    // shop's message.
    let editor = staff_with(&["admin.access", "contact.read"]).await?;
    let path = format!("/admin/messages/{}?site={}", message.id, shop.id);
    app.get(&path)
        .acting_as(&editor)
        .with_session(json!({ "admin_site": 1 }))
        .await
        .assert_ok()
        .assert_session_has("admin_site", shop.id);
    // Someone who doesn't work on the shop stays where they are, and the shop's row stays hidden.
    let main_editor = User::factory().with_two_factor().create().await?;
    create!(SiteRole {
        site_id: 1u64,
        user_id: main_editor.id,
        role: &editor.role
    })
    .await?;
    app.get(&path)
        .acting_as(&main_editor)
        .with_session(json!({ "admin_site": 1 }))
        .await
        .assert_not_found();

    Ok(())
}

/// Someone who is staff on one site only (a role there, a customer everywhere else) hears about
/// what happens on that site.
#[cfg(module = "contact")]
#[laravel::test]
async fn site_26_staff_of_one_site_get_its_notices(_app: Application) -> laravel::Result<()> {
    use app::notices::{Audience, recipients};

    let shop = shop().await?;
    let readers = staff_with(&["admin.access", "contact.read"]).await?;
    let manager = User::factory().with_two_factor().create().await?;
    create!(SiteRole {
        site_id: shop.id,
        user_id: manager.id,
        role: &readers.role
    })
    .await?;
    let reader = Audience::Permission(app::modules::contact::READ);

    app::support::sites::enter(shop.id);
    let on_shop: Vec<u64> = recipients(&reader, None).await?.iter().map(|user| user.id).collect();
    app::support::sites::enter(1);
    let on_main: Vec<u64> = recipients(&reader, None).await?.iter().map(|user| user.id).collect();
    app::support::sites::leave();

    assert!(on_shop.contains(&manager.id), "{on_shop:?}");
    assert!(!on_main.contains(&manager.id), "{on_main:?}");

    Ok(())
}

/// Without `SITE_URL`, one process serves the site and the admin on `APP_URL`, and links to the
/// default site are on it rather than relative.
#[laravel::test]
async fn site_27_without_site_url_the_default_site_is_on_app_url(_app: Application) -> laravel::Result<()> {
    let url = app::support::sites::url_of(1).await?;
    assert!(url.starts_with("http"), "{url}");
    assert_eq!(url, app::support::seo::site_base());

    Ok(())
}

fn with_site_url() -> Application {
    app::testing::configure()
        .with_envs([("APP_URL", "https://www.example.test"), ("SITE_URL", "https://www.example.test")])
        .create()
}
