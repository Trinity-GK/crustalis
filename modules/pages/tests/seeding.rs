//! The pages module's sample content: the default seeder's welcome page, the demo's pages, global and
//! menu links, and the showcase's blog (`SeedHooks::seed`, `demo` and `showcase`).

use app::models::User;
use cms_module_pages::models::{ContentGlobal, Page, PageChange, PageRevision, PageStatus, PageTranslation};
use laravel::testing::prelude::*;

#[laravel::test]
async fn seeding_1_the_default_seeder_adds_one_welcome_page(_app: Application) -> laravel::Result<()> {
    app::seeders::database().await?;
    app::seeders::database().await?;

    let welcome = Page::on_site().filter(Page::slug.eq("welcome")).get().await?;
    assert_eq!(welcome.len(), 1, "seeding twice adds it once");
    assert_eq!(welcome[0].status, PageStatus::Published);

    Ok(())
}

#[laravel::test]
async fn seeding_2_the_demo_has_pages_in_every_state(_app: Application) -> laravel::Result<()> {
    app::seeders::demo().await?;
    app::seeders::demo().await?;

    let admin = User::first_where(User::email.eq("demo-admin@example.test")).await?.unwrap();
    let writer = User::first_where(User::email.eq("demo-writer@example.test")).await?.unwrap();

    let about = Page::on_site().filter(Page::slug.eq("about")).first().await?.unwrap();
    assert_eq!(about.author_id, Some(admin.id));
    assert_eq!(about.status, PageStatus::Published);
    let tags: Vec<String> = about.tags().get().await?.into_iter().map(|tag| tag.name).collect();
    assert_eq!(tags.len(), 2, "{tags:?}");
    assert!(
        PageTranslation::query()
            .filter(PageTranslation::page_id.eq(about.id) & PageTranslation::locale.eq("ja"))
            .first()
            .await?
            .is_some()
    );

    let changes = PageChange::query().get().await?;
    assert_eq!(changes.len(), 1, "running it twice proposes nothing more");
    assert_eq!((changes[0].page_id, changes[0].user_id), (about.id, Some(writer.id)));

    let draft = Page::on_site().filter(Page::slug.eq("spring-launch")).first().await?.unwrap();
    assert_eq!(draft.author_id, Some(writer.id));
    assert_ne!(draft.status, PageStatus::Published);
    assert!(Page::on_site().filter(Page::deleted_at.is_not_null()).first().await?.is_some());

    assert!(ContentGlobal::on_site().filter(ContentGlobal::key.eq("company")).first().await?.is_some());
    if app::modules::is_installed("menus") {
        let linked: Vec<Option<u64>> = laravel::db::table("menu_items").pluck("page_id").await?;
        assert_eq!(linked.into_iter().flatten().collect::<Vec<_>>(), [about.id], "the main menu links the about page");
    }

    Ok(())
}

fn showcase() -> Application {
    app::testing::configure().with_env("SHOWCASE_MODE", "true").create()
}

#[laravel::test(app = showcase)]
async fn seeding_3_the_showcase_has_a_translated_blog(_app: Application) -> laravel::Result<()> {
    app::seeders::showcase().await?;

    let posts = Page::on_site().filter(Page::content_type.eq("post")).get().await?;
    assert!(posts.len() >= 9, "{} posts", posts.len());
    assert!(PageTranslation::query().count().await? >= 8);
    assert!(PageRevision::query().count().await? > 0, "some posts have saved versions");
    let scheduled = posts.iter().filter(|post| post.published_at.is_some_and(|at| at > laravel::now().timestamp())).count();
    assert_eq!(scheduled, 1, "one post waits for its time");

    Ok(())
}
