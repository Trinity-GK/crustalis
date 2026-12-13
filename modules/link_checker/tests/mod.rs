//! The broken-link checker: links in published pages are checked against the site's own pages and,
//! for other sites, over HTTP (faked here), never reaching private addresses.

use app::models::User;
use cms_module_pages::models::{Page, PageRedirect};
use app::modules::link_checker::checker::{self as link_checker, Outcome};
use app::modules::link_checker::models::Link;
use laravel::http::Method;
use laravel::http::client::{self, Request};
use laravel::model::create;
use laravel::testing::prelude::*;

fn checker() -> Application {
    app::testing::configure()
        .with_env("LINK_CHECK_HOST_DELAY_MS", "0")
        .create()
}

const BODY: &str = "\
[About](/pages/about) [Gone](/pages/nowhere) [Old](/pages/old-about) [Feed](/feed.xml) [Top](#top)
[Mail](mailto:team@example.com) [Logo](/storage/logo.png)
[Fine](https://fine.example/a) [No head](https://nohead.example/b) [Missing](https://missing.example/c)
[Moved](https://moved.example/d) [Sneaky](https://sneaky.example/e) [Local](http://127.0.0.1:6379/)
";

async fn pages() -> laravel::Result<(Page, Page)> {
    let about = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    PageRedirect::remember(about.site_id, about.id, "", "old-about", "about").await?;
    let home = create!(Page::factory().published() { title: "Links", slug: "links", body: BODY }).await?;
    // Drafts aren't checked.
    create!(Page::factory() { title: "Draft", slug: "draft", body: "[Draft link](https://draft.example/)" }).await?;

    Ok((about, home))
}

fn fake() -> client::HttpFake {
    client::fake()
        .with("fine.example/*", 200)
        .with("nohead.example/*", |request: &Request| {
            match request.method() == Method::HEAD {
                true => client::response().status(405),
                false => client::response().status(200),
            }
        })
        .with("missing.example/*", 404)
        .with(
            "moved.example/*",
            client::response()
                .status(301)
                .header("location", "https://fine.example/new"),
        )
        .with(
            "sneaky.example/*",
            client::response()
                .status(302)
                .header("location", "http://169.254.169.254/latest/meta-data"),
        )
        .prevent_stray_requests()
}

async fn status(url: &str) -> laravel::Result<(String, Option<String>)> {
    let link = Link::query()
        .filter(Link::url.eq(url))
        .first()
        .await?
        .unwrap_or_else(|| panic!("{url} wasn't found"));

    Ok((link.status, link.note))
}

#[laravel::test(app = checker)]
async fn links_1_the_job_checks_every_link_in_live_pages(_app: Application) -> laravel::Result<()> {
    let (_, page) = pages().await?;
    let http = fake();

    let outcome = link_checker::check_all().await?;
    assert_eq!(outcome, Outcome { links: 11, broken: 2 });

    assert_eq!(status("/pages/about").await?.0, "ok");
    assert_eq!(status("/feed.xml").await?.0, "ok");
    assert_eq!(status("/pages/nowhere").await?.0, "broken");
    assert_eq!(
        status("/pages/old-about").await?,
        ("redirected".to_owned(), Some("Now at /pages/about".to_owned()))
    );
    assert_eq!(status("/storage/logo.png").await?.0, "skipped");
    assert_eq!(status("https://fine.example/a").await?.0, "ok");
    assert_eq!(status("https://nohead.example/b").await?.0, "ok");
    assert_eq!(status("https://missing.example/c").await?.0, "broken");
    assert_eq!(status("https://moved.example/d").await?.0, "redirected");
    assert_eq!(status("https://sneaky.example/e").await?.0, "skipped");
    assert_eq!(status("http://127.0.0.1:6379/").await?.0, "skipped");
    assert!(
        Link::query()
            .filter(Link::url.contains("draft.example"))
            .first()
            .await?
            .is_none()
    );

    // HEAD first, GET when refused; a polite agent; never a private address.
    http.assert_sent(|request| request.url().contains("nohead.example") && request.method() == Method::GET);
    http.assert_not_sent(|request| request.url().contains("fine.example/a") && request.method() == Method::GET);
    http.assert_sent(|request| {
        request
            .header("user-agent")
            .is_some_and(|agent| agent.contains("link checker"))
    });
    http.assert_not_sent(|request| request.url().contains("169.254.169.254") || request.url().contains("127.0.0.1"));

    // Which pages use a link is kept.
    let link = Link::query()
        .filter(Link::url.eq("/pages/nowhere"))
        .first()
        .await?
        .unwrap();
    let pages: Vec<u64> = laravel::db::table("link_pages")
        .filter(laravel::db::col("link_id").eq(link.id))
        .pluck("page_id")
        .await?;
    assert_eq!(pages, vec![page.id]);

    Ok(())
}

#[laravel::test(app = checker)]
async fn links_2_links_no_page_uses_are_forgotten(_app: Application) -> laravel::Result<()> {
    let (_, mut page) = pages().await?;
    let _http = fake();
    link_checker::check_all().await?;

    laravel::model::update!(page {
        body: "[About](/pages/about)"
    })
    .await?;
    let outcome = link_checker::check_all().await?;

    assert_eq!(outcome, Outcome { links: 1, broken: 0 });

    Ok(())
}

#[laravel::test(app = checker)]
async fn links_3_staff_see_broken_links_with_their_pages(app: Application) -> laravel::Result<()> {
    pages().await?;
    let _http = fake();
    let editor = User::factory().editor().with_two_factor().create().await?;
    let member = User::factory().create().await?;

    app.post("/admin/links/checks")
        .acting_as(&editor)
        .await
        .assert_redirect();

    app.get("/admin/links")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("admin/links/Index")
        .equals("reports.0.link.url", "/pages/nowhere")
        .equals("reports.0.pages.0.title", "Links")
        .equals("checked", 11);

    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("cards.link_checker.broken", 2);

    app.get("/admin/links").acting_as(&member).await.assert_forbidden();
    app.post("/admin/links/checks")
        .acting_as(&member)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn links_6_links_are_checked_on_a_schedule(app: Application) {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("links:check");
}

fn switched_off() -> Application {
    app::testing::with_module("link_checker", false).create()
}

#[laravel::test(app = switched_off)]
async fn links_7_switched_off_nothing_is_checked_or_shown(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/links").acting_as(&editor).await.assert_not_found();
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .missing("cards.link_checker");
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_missing("links:check");

    Ok(())
}

#[laravel::test]
async fn links_tools_list_broken_links_with_their_pages(_app: Application) -> laravel::Result<()> {
    let config = laravel::config();
    let page = create!(Page::factory().published() { title: "Links", slug: "links" }).await?;
    let link = create!(Link {
        url_hash: "0".repeat(64),
        url: "https://missing.example/c",
        external: true,
        status: "broken",
        status_code: Some(404i64),
    })
    .await?;
    laravel::db::table("link_pages")
        .insert(laravel::db::values! { link_id: link.id, page_id: page.id })
        .await?;

    let member = app::testing::staff_with(&["admin.access"]).await?;
    assert!(
        app::tools::call(&member, &config, false, "broken_links_list", json!({}))
            .await
            .is_err()
    );

    let editor = User::factory().editor().with_two_factor().create().await?;
    let found = app::tools::call(&editor, &config, false, "broken_links_list", json!({}))
        .await
        .unwrap();
    assert_eq!(found["links"][0]["link"]["url"], "https://missing.example/c");
    assert_eq!(found["links"][0]["link"]["status_code"], 404);
    assert_eq!(found["links"][0]["pages"][0]["title"], "Links");

    Ok(())
}

#[laravel::test(app = checker)]
async fn links_9_each_site_has_its_own_links(_app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site { key: "shop", name: "Shop", hosts: r#"["shop.test"]"# }).await?;
    create!(Page::factory().published() { slug: "about", title: "About" }).await?;
    create!(Page::factory().published() { slug: "shop-home", body: "[About](/pages/about)", site_id: shop.id }).await?;
    create!(Page::factory().published() { slug: "main-home", body: "[About](/pages/about)" }).await?;
    let _http = fake();

    let (links, broken) = link_checker::check_every_site().await?;

    // `/pages/about` is a page on the main site only, so it's broken on the shop.
    assert_eq!((links, broken), (2, 1));
    let shop_link = Link::query().filter(Link::site_id.eq(shop.id)).first().await?.expect("the shop's link");
    assert_eq!(shop_link.status, "broken");
    let main_link = Link::query().filter(Link::site_id.eq(1)).first().await?.expect("the main site's link");
    assert_eq!(main_link.status, "ok");

    Ok(())
}
