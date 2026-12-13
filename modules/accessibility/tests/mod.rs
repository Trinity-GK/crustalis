//! The accessibility check: live pages and their translations are checked as the site renders
//! them, staff see each page's problems with how to fix them, a fixed page clears, and the theme's
//! contrast is shown.

use app::models::User;
use app::modules::accessibility::checker::{self, CheckPages, Outcome};
use app::modules::accessibility::models::Finding;
use cms_module_pages::models::{Page, PageTranslation};
use laravel::model::{create, update};
use laravel::queue;
use laravel::testing::prelude::*;

async fn rules_of(page: &Page) -> laravel::Result<Vec<String>> {
    Ok(Finding::query()
        .filter(Finding::page_id.eq(page.id))
        .order_by(Finding::id)
        .get()
        .await?
        .into_iter()
        .map(|finding| finding.rule)
        .collect())
}

/// The plan's "done when": an image without alt text and a link with no text both show, and fixing
/// them clears the page on the next run.
#[laravel::test]
async fn accessibility_1_problems_show_and_a_fix_clears_them(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory().published() {
        title: "Our studio",
        slug: "studio",
        body: "![](/storage/studio.jpg)\n\nSee [](/pages/prices) for prices.\n\n## Hours\n\nOpen daily.",
    })
    .await?;
    // Drafts aren't on the site, so they aren't checked.
    create!(Page::factory() { title: "Draft", slug: "draft", body: "![](/storage/x.jpg)" }).await?;
    Finding::query().delete().await?;

    app.command("accessibility:check").await.assert_successful();
    assert_eq!(rules_of(&page).await?, ["image-alt", "link-empty"]);

    let editor = User::factory().editor().with_two_factor().create().await?;
    app.get("/admin/accessibility")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .component("admin/accessibility/Index")
        .has_count("pages", 1)
        .equals("pages.0.title", "Our studio")
        .equals(
            "pages.0.problems.0.message",
            "An image has no alt text: /storage/studio.jpg",
        )
        .equals("pages.0.problems.1.message", "A link has no text: /pages/prices")
        .equals("pages.0.problems.1.severity", "error")
        .equals("checkedPages", 1);
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("cards.accessibility.pages", 1);

    let mut page = page;
    update!(page {
        body: "![The studio’s live room](/storage/studio.jpg)\n\nSee [our prices](/pages/prices).\n\n## Hours"
    })
    .await?;
    // Saving checks the page again at once.
    assert!(rules_of(&page).await?.is_empty());
    app.command("accessibility:check").await.assert_successful();
    app.get("/admin/accessibility")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("pages", 0);
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .missing("cards.accessibility");

    Ok(())
}

/// Headings, translations, and a page that leaves the site.
#[laravel::test]
async fn accessibility_2_translations_are_checked_and_a_page_taken_down_clears(
    _app: Application,
) -> laravel::Result<()> {
    let mut page = create!(Page::factory().published() { slug: "guide", body: "## Start\n\n#### Too deep" }).await?;
    create!(PageTranslation {
        page_id: page.id,
        locale: "ja",
        title: "ガイド",
        slug: "gaido",
        body: "# 二つ目の見出し",
    })
    .await?;

    let outcome = checker::check_all().await?;
    assert_eq!(outcome, Outcome { pages: 1, problems: 2 });
    let found = Finding::query()
        .filter(Finding::page_id.eq(page.id))
        .order_by(Finding::id)
        .get()
        .await?;
    assert_eq!(
        found
            .iter()
            .map(|finding| (finding.rule.as_str(), finding.locale.as_str()))
            .collect::<Vec<_>>(),
        [("heading-skip", "en"), ("heading-h1", "ja")]
    );
    assert_eq!(found[0].severity, "warning");

    update!(page {
        status: cms_module_pages::models::PageStatus::Draft
    })
    .await?;
    assert!(rules_of(&page).await?.is_empty(), "a page off the site keeps nothing");

    Ok(())
}

#[laravel::test]
async fn accessibility_3_staff_who_see_pages_use_it(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let editor = User::factory().editor().with_two_factor().create().await?;
    let member = User::factory().create().await?;

    app.get("/admin/accessibility")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("theme.light", 7)
        .has_count("theme.dark", 7)
        .equals("theme.light.0.label", "Text")
        .equals("theme.light.0.passes", true)
        .equals("declaresLanguage", true)
        .equals("lastChecked", serde_json::Value::Null);

    app.post("/admin/accessibility/checks")
        .acting_as(&editor)
        .await
        .assert_redirect();
    queue.assert_pushed_where::<CheckPages>(|job| job.site == 1);

    app.get("/admin/accessibility")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.post("/admin/accessibility/checks")
        .acting_as(&member)
        .await
        .assert_forbidden();
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("accessibility:check");

    Ok(())
}

fn switched_off() -> Application {
    app::testing::with_module("accessibility", false).create()
}

#[laravel::test(app = switched_off)]
async fn accessibility_4_switched_off_nothing_is_checked_or_shown(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    create!(Page::factory().published() { slug: "plain", body: "![](/storage/x.jpg)" }).await?;

    assert_eq!(Finding::query().count().await?, 0);
    app.get("/admin/accessibility")
        .acting_as(&editor)
        .await
        .assert_not_found();
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_missing("accessibility:check");

    Ok(())
}

#[laravel::test]
async fn accessibility_5_each_site_is_checked_on_its_own(_app: Application) -> laravel::Result<()> {
    let shop = create!(app::models::Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    create!(Page::factory().published() { slug: "shop-home", body: "![](/x.jpg)", site_id: shop.id }).await?;
    create!(Page::factory().published() { slug: "main-home", body: "Fine." }).await?;

    let outcome = checker::check_every_site().await?;

    assert_eq!(outcome, Outcome { pages: 2, problems: 1 });
    let finding = Finding::query().first().await?.expect("the shop's problem");
    assert_eq!(finding.site_id, shop.id);

    Ok(())
}
