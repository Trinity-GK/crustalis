// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::models::User;
use cms_module_pages::models::{Page, PageStatus};
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_1_slugs_must_be_url_safe(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    for slug in ["../etc/passwd", "Has Spaces", "double--dash", "-leading", "trailing-"] {
        app.post("/admin/pages")
            .acting_as(&editor)
            .form([("title", "Bad"), ("slug", slug), ("body", "Hello"), ("status", "draft")])
            .await
            .assert_invalid(&["slug"]);
    }

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_1_slugs_are_unique(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let page = Page::factory().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .form([
            ("title", "Copy"),
            ("slug", page.slug.as_str()),
            ("body", "Hello"),
            ("status", "draft"),
        ])
        .await
        .assert_invalid(&["slug"]);

    Ok(())
}

#[laravel::test]
async fn page_2_page_3_drafts_are_hidden_except_from_staff(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let user = User::factory().create().await?;
    let editor = editor().await?;
    let url = format!("/pages/{}", page.slug);

    app.get(&url).await.assert_not_found();
    app.get(&url).acting_as(&user).await.assert_not_found();
    app.get(&url).acting_as(&editor).await.assert_ok();
    app.get("/pages/does-not-exist").await.assert_not_found();

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_4_published_at_is_kept_on_edits_and_cleared_on_unpublish(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .form([
            ("title", "About"),
            ("slug", "about"),
            ("body", "Hi"),
            ("status", "published"),
        ])
        .await
        .assert_redirect_contains("/admin/pages/");

    let page = Page::first_where(Page::slug.eq("about")).await?.unwrap();
    let first_published = page.published_at.expect("published pages get published_at");

    app.travel(1.hours());

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .form([
            ("title", "About us"),
            ("slug", "about"),
            ("body", "Hi"),
            ("status", "published"),
        ])
        .await
        .assert_redirect();

    let page = page.fresh().await?.unwrap();
    assert_eq!(page.published_at, Some(first_published));

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .form([
            ("title", "About us"),
            ("slug", "about"),
            ("body", "Hi"),
            ("status", "draft"),
        ])
        .await
        .assert_redirect();

    assert_eq!(page.fresh().await?.unwrap().published_at, None);

    Ok(())
}

#[laravel::test]
async fn page_5_home_lists_only_published_pages(app: Application) -> laravel::Result<()> {
    let published = Page::factory().published().create().await?;
    let draft = Page::factory().create().await?;

    app.get("/")
        .await
        .assert_ok()
        .assert_see(&published.title)
        .assert_dont_see(&draft.title);

    Ok(())
}

#[laravel::test]
async fn page_6_bodies_are_markdown_rendered_and_sanitized(app: Application) -> laravel::Result<()> {
    let page = create!(Page {
        title: "Markdown",
        slug: "markdown",
        body: "## Hello

**bold** <script>alert(1)</script> <img src=x onerror=alert(1)> [x](javascript:alert(1))",
        status: PageStatus::Published,
        published_at: laravel::now(),
    })
    .await?;

    app.get(format!("/pages/{}", page.slug))
        .await
        .assert_ok()
        .assert_dont_see_html("<script>alert(1)</script>")
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains("<h2>Hello</h2>")
                && html.contains("<strong>bold</strong>")
                && !html.contains("<script")
                && !html.contains("onerror")
                && !html.contains("javascript:")
        });

    Ok(())
}

#[laravel::test]
async fn page_6_visitors_never_get_the_raw_markdown(app: Application) -> laravel::Result<()> {
    let author = User::factory().editor().create().await?;
    create!(Page::factory().published() {
        slug: "notes",
        author_id: author.id,
        body: "Hello <!-- internal: price TBD -->",
    })
    .await?;

    let page = app.get("/pages/notes").await;
    page.assert_dont_see_html("price TBD")
        .assert_inertia()
        .has("page.title")
        .missing("page.body")
        .missing("page.author_id")
        .missing("page.deleted_at");

    app.get("/")
        .await
        .assert_dont_see_html("price TBD")
        .assert_inertia()
        .has("pages.0.url")
        .missing("pages.0.body");

    Ok(())
}

#[cfg(all(module = "accounts", module = "admin"))]
#[laravel::test]
async fn page_7_deleting_a_user_keeps_their_pages(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().with_two_factor().create().await?;
    let author = User::factory().editor().with_two_factor().create().await?;
    let page = create!(Page::factory() { author_id: author.id }).await?;

    app.delete(format!("/admin/users/{}", author.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_redirect();

    let page = page.fresh().await?.expect("the page survives");
    assert_eq!(page.author_id, None);

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_17_pages_nest_under_parents(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let about = create!(Page::factory().published() { slug: "about", title: "About" }).await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .json(json!({ "title": "Team", "slug": "team", "body": "x", "status": "published", "parent_id": about.id }))
        .await
        .assert_redirect_contains("/admin/pages/");

    app.get("/pages/about/team")
        .await
        .assert_ok()
        .assert_inertia()
        .equals("page.url", "/pages/about/team")
        .equals("ancestors", json!([{ "title": "About", "url": "/pages/about" }]));
    app.get("/pages/team").await.assert_redirect_to("/pages/about/team");

    // Renaming the parent moves the child; the old address still leads there.
    app.put(format!("/admin/pages/{}", about.id))
        .acting_as(&editor)
        .json(json!({ "title": "About", "slug": "company", "body": "x", "status": "published" }))
        .await
        .assert_redirect();
    app.get("/pages/company/team").await.assert_ok();
    app.get("/pages/about/team")
        .await
        .assert_redirect_to("/pages/company/team");

    // A page can't go under itself or under a page below it.
    let team = Page::first_where(Page::slug.eq("team")).await?.unwrap();
    for parent in [about.id, team.id] {
        app.put(format!("/admin/pages/{}", about.id))
            .acting_as(&editor)
            .json(
                json!({ "title": "About", "slug": "company", "body": "x", "status": "published", "parent_id": parent }),
            )
            .await
            .assert_invalid(&["parent_id"]);
    }

    // A parent that isn't live is left out of the trail.
    app.put(format!("/admin/pages/{}", about.id))
        .acting_as(&editor)
        .json(json!({ "title": "About", "slug": "company", "body": "x", "status": "draft" }))
        .await
        .assert_redirect();
    app.get("/pages/company/team")
        .await
        .assert_inertia()
        .equals("ancestors", json!([]));

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_18_a_page_can_be_duplicated_as_a_draft(app: Application) -> laravel::Result<()> {
    use cms_module_pages::models::PageTranslation;

    let editor = editor().await?;
    let parent = create!(Page::factory().published() { slug: "company", title: "Company" }).await?;
    let page = create!(Page::factory().published() {
        slug: "about",
        title: "About",
        body: "Who we are.",
        parent_id: parent.id,
    })
    .await?;
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({ "title": "About", "slug": "about", "body": "Who we are.", "status": "published", "parent_id": parent.id, "tags": ["Team"] }))
        .await
        .assert_redirect();
    create!(PageTranslation {
        page_id: page.id,
        locale: "ja",
        title: "会社概要",
        slug: "gaiyou",
        body: "私たちについて。",
    })
    .await?;

    let response = app
        .post(format!("/admin/pages/{}/copies", page.id))
        .acting_as(&editor)
        .await;
    let copy = Page::first_where(Page::slug.eq("about-copy")).await?.expect("the copy");
    response.assert_redirect_to(format!("/admin/pages/{}/edit", copy.id));

    assert_eq!(copy.title, "About (copy)");
    assert_eq!(copy.body, "Who we are.");
    assert_eq!(copy.status, PageStatus::Draft);
    assert_eq!(copy.published_at, None);
    assert_eq!(copy.parent_id, Some(parent.id));
    assert_eq!(copy.author_id, Some(editor.id));
    let tags: Vec<String> = copy.tags().get().await?.into_iter().map(|tag| tag.name).collect();
    assert_eq!(tags, ["Team"]);
    let translations = PageTranslation::of(&copy).await?;
    assert_eq!(translations.len(), 1);
    assert_eq!(
        (translations[0].title.as_str(), translations[0].slug.as_str()),
        ("会社概要", "gaiyou-copy")
    );

    // A draft: visitors can't see it. A second copy takes the next free slug.
    app.get("/pages/company/about-copy").await.assert_not_found();
    app.post(format!("/admin/pages/{}/copies", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    assert!(Page::first_where(Page::slug.eq("about-copy-2")).await?.is_some());

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_18_only_people_who_create_pages_duplicate_them(app: Application) -> laravel::Result<()> {
    let customer = User::factory().create().await?;
    let page = Page::factory().create().await?;
    let trashed = Page::factory().trashed().create().await?;

    app.post(format!("/admin/pages/{}/copies", page.id))
        .acting_as(&customer)
        .await
        .assert_forbidden();
    app.post(format!("/admin/pages/{}/copies", trashed.id))
        .acting_as(&editor().await?)
        .await
        .assert_not_found();
    assert_eq!(Page::query().count().await?, 2);

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn admin_4_the_command_palette_finds_pages_by_title(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    create!(Page::factory() { title: "Pricing plans", slug: "pricing" }).await?;
    create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    create!(Page::factory().trashed() { title: "Old pricing", slug: "old-pricing" }).await?;

    app.get("/admin/page-search?search=pric")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.title", "Pricing plans")
        .assert_json_path("0.status", "draft");
    app.get("/admin/page-search")
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_json_count(2);
    app.get("/admin/page-search?search=pric")
        .acting_as(&User::factory().create().await?)
        .await
        .assert_forbidden();

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_19_the_list_shows_scheduled_pages_on_their_own(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    create!(Page::factory().published() { title: "Live", slug: "live" }).await?;
    create!(Page::factory() { title: "Draft", slug: "draft" }).await?;
    let later = create!(Page::factory().published() {
        title: "Later",
        slug: "later",
        published_at: laravel::now().plus(2.days()),
    })
    .await?;

    app.get("/admin/pages?show=scheduled")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("pages.data", 1)
        .equals("pages.data.0.id", later.id)
        .equals("filters.show", "scheduled");

    Ok(())
}

#[cfg(module = "admin")]
#[laravel::test]
async fn page_20_the_trash_says_what_each_item_was_and_where_it_lived(app: Application) -> laravel::Result<()> {
    let editor = editor().await?;
    let post =
        create!(Page::factory().post() { title: "Old news", slug: "old-news", deleted_at: Some(laravel::now()) })
            .await?;
    let page =
        create!(Page::factory() { title: "Old page", slug: "old-page", deleted_at: Some(laravel::now()) }).await?;

    app.get("/admin/pages/trash")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals(&format!("kinds.{}.type", post.id), "Post")
        .equals(&format!("kinds.{}.address", post.id), "/blog/old-news")
        .equals(&format!("kinds.{}.type", page.id), "Page")
        .equals(&format!("kinds.{}.address", page.id), "/pages/old-page");

    Ok(())
}

#[laravel::test]
async fn page_status_enum_is_shared(_app: Application) {
    assert_eq!(serde_json::to_value(cms_module_pages::models::PageStatus::Published).unwrap(), "published");
}
