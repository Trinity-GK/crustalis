//! Flags staff switch per role and share of visitors, the blocks that follow them, and experiments
//! that count only visitors who agreed to analytics (or are signed in), never staff or bots, and
//! end by putting the kept version in the pages.

use app::models::{AuditLog, User};
use app::testing::{staff_with, with_module};
use cms_module_feature_flags::models::{Experiment, FeatureFlag};
use cms_module_pages::models::{Page, PageRevision};
use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::prelude::*;

const VISITOR: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

fn agreed() -> String {
    format!("v1.10.{VISITOR}")
}

fn declined() -> String {
    format!("v1.00.{VISITOR}")
}

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

async fn results(experiment: &Experiment) -> laravel::Result<Vec<(i64, i64, i64)>> {
    db::table("experiment_results")
        .filter(col("experiment_id").eq(experiment.id))
        .select(("version", "visitors", "conversions"))
        .get()
        .await
}

#[laravel::test]
async fn flags_1_staff_with_the_permission_add_change_and_remove_flags(app: Application) -> laravel::Result<()> {
    let manager = staff_with(&["admin.access", "feature_flags.manage"]).await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/feature-flags").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/feature-flags")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/feature_flags/Index");

    let flag = json!({ "key": "new-pricing", "description": "The 2027 prices", "state": "some", "roles": ["editor"], "percent": 20 });
    app.post("/admin/feature-flags/flags")
        .acting_as(&manager)
        .json(flag.clone())
        .await
        .assert_redirect();
    let saved = FeatureFlag::query().first().await?.expect("saved");
    assert_eq!((saved.state.as_str(), saved.roles.as_str(), saved.percent), ("some", "editor", 20));

    app.post("/admin/feature-flags/flags")
        .acting_as(&manager)
        .json(flag)
        .await
        .assert_invalid(&["key"]);
    app.post("/admin/feature-flags/flags")
        .acting_as(&manager)
        .json(json!({ "key": "Not OK", "state": "sometimes", "percent": 101 }))
        .await
        .assert_invalid(&["key", "state", "percent"]);

    app.put(format!("/admin/feature-flags/flags/{}", saved.id))
        .acting_as(&manager)
        .json(json!({ "key": "new-pricing", "state": "on" }))
        .await
        .assert_redirect();
    app.delete(format!("/admin/feature-flags/flags/{}", saved.id))
        .acting_as(&manager)
        .await
        .assert_redirect();
    assert_eq!(FeatureFlag::query().count().await?, 0);

    let events: Vec<String> = AuditLog::query()
        .order_by(AuditLog::id)
        .get()
        .await?
        .into_iter()
        .map(|entry| entry.event)
        .filter(|event| event.starts_with("feature_flag."))
        .collect();
    assert_eq!(events, ["feature_flag.created", "feature_flag.updated", "feature_flag.deleted"]);

    Ok(())
}

#[laravel::test]
async fn flags_2_each_visitor_gets_the_flags_on_for_them(app: Application) -> laravel::Result<()> {
    create!(FeatureFlag::factory() { key: "everyone", state: "on" }).await?;
    create!(FeatureFlag::factory() { key: "nobody", state: "off" }).await?;
    create!(FeatureFlag::factory() { key: "editors", state: "some", roles: "editor" }).await?;
    create!(FeatureFlag::factory() { key: "rollout", state: "some", percent: 100 }).await?;
    let editor = User::factory().editor().create().await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("modules.feature_flags.flags.everyone", true)
        .equals("modules.feature_flags.flags.nobody", false)
        .equals("modules.feature_flags.flags.editors", false)
        .equals("modules.feature_flags.flags.rollout", false);
    app.get("/")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("modules.feature_flags.flags.editors", true)
        .equals("modules.feature_flags.flags.rollout", true);

    // A guest counts once they agree to analytics; not before, and never a bot.
    app.get("/")
        .cookie("cms_consent", agreed())
        .await
        .assert_inertia()
        .equals("modules.feature_flags.flags.rollout", true)
        .equals("modules.feature_flags.flags.editors", false);
    app.get("/")
        .cookie("cms_consent", declined())
        .await
        .assert_inertia()
        .equals("modules.feature_flags.flags.rollout", false);
    app.get("/")
        .cookie("cms_consent", agreed())
        .header("user-agent", "Googlebot/2.1")
        .await
        .assert_inertia()
        .equals("modules.feature_flags.flags.rollout", false);

    assert!(cms_module_feature_flags::active("everyone").await?);
    assert!(!cms_module_feature_flags::active("missing").await?);

    Ok(())
}

#[laravel::test]
async fn flags_3_blocks_keep_what_the_sites_script_needs(app: Application) -> laravel::Result<()> {
    create!(Page::factory().published() {
        title: "Book",
        slug: "book",
        body: "```flag\nkey: new-pricing\nNew **prices**\n```\n\n```experiment\nkey: hero\n---\n## Book a table\n---\n## Dinner is waiting\n```\n",
    })
    .await?;

    app.get("/pages/book")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(r#"<div class="feature_flags-flag" data-feature_flags-key="new-pricing">"#)
                && html.contains(r#"<div class="feature_flags-experiment" data-feature_flags-key="hero">"#)
                && html.matches(r#"<div class="feature_flags-version">"#).count() == 2
        });

    Ok(())
}

#[laravel::test]
async fn flags_4_experiments_count_visitors_who_agreed_and_nobody_else(app: Application) -> laravel::Result<()> {
    let experiment = create!(Experiment::factory() { key: "hero", goal: "/contact" }).await?;

    app.get("/")
        .cookie("cms_consent", agreed())
        .await
        .assert_inertia()
        .satisfies("modules.feature_flags.experiments.hero.bucket", |bucket: Option<u32>| bucket.is_some())
        .equals("modules.feature_flags.experiments.hero.goal", "/contact");
    app.get("/")
        .cookie("cms_consent", declined())
        .await
        .assert_inertia()
        .equals("modules.feature_flags.experiments.hero.bucket", serde_json::Value::Null);

    let view = json!({ "experiment": "hero", "versions": 2 });
    app.post("/feature-flags/views")
        .cookie("cms_consent", agreed())
        .json(view.clone())
        .await
        .assert_ok()
        .assert_json_path("counted", true);
    app.post("/feature-flags/conversions")
        .cookie("cms_consent", agreed())
        .json(json!({ "experiment": "hero" }))
        .await
        .assert_json_path("counted", true);

    // Not counted: no consent, a bot, staff, or more versions than an experiment may have.
    app.post("/feature-flags/views")
        .cookie("cms_consent", declined())
        .json(view.clone())
        .await
        .assert_json_path("counted", false);
    app.post("/feature-flags/views")
        .cookie("cms_consent", agreed())
        .header("user-agent", "Googlebot/2.1")
        .json(view.clone())
        .await
        .assert_json_path("counted", false);
    app.post("/feature-flags/views")
        .acting_as(&admin().await?)
        .json(view)
        .await
        .assert_json_path("counted", false);
    app.post("/feature-flags/views")
        .cookie("cms_consent", agreed())
        .json(json!({ "experiment": "hero", "versions": 11 }))
        .await
        .assert_invalid(&["versions"]);

    let experiment = experiment.fresh().await?.unwrap();
    assert_eq!(experiment.versions, 2);
    let counted = results(&experiment).await?;
    assert_eq!(counted.len(), 1, "one visitor, one version");
    assert_eq!((counted[0].1, counted[0].2), (1, 1));

    let manager = admin().await?;
    app.get(format!("/admin/feature-flags/experiments/{}", experiment.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .has_count("results", 2)
        .equals(&format!("results.{}.visitors", counted[0].0), 1);

    Ok(())
}

#[laravel::test]
async fn flags_5_keeping_a_version_puts_it_in_the_pages(app: Application) -> laravel::Result<()> {
    let manager = admin().await?;
    app.post("/admin/feature-flags/experiments")
        .acting_as(&manager)
        .json(json!({ "key": "hero", "name": "Hero headline", "goal": "/contact" }))
        .await
        .assert_redirect();
    let experiment = Experiment::query().first().await?.expect("started");
    let page = create!(Page::factory().published() {
        title: "Book",
        slug: "book",
        body: "Intro\n\n```experiment\nkey: hero\n---\n## Book a table\n---\n## Dinner is waiting\n```\n",
    })
    .await?;

    app.get(format!("/admin/feature-flags/experiments/{}", experiment.id))
        .acting_as(&manager)
        .await
        .assert_inertia()
        .equals("pages.0.title", "Book");

    app.post(format!("/admin/feature-flags/experiments/{}/winner", experiment.id))
        .acting_as(&manager)
        .json(json!({ "version": 1 }))
        .await
        .assert_redirect();

    assert_eq!(page.fresh().await?.unwrap().body, "Intro\n\n## Dinner is waiting\n");
    let revisions = PageRevision::query().filter(PageRevision::page_id.eq(page.id)).count().await?;
    assert_eq!(revisions, 1, "the page before is kept");
    let experiment = experiment.fresh().await?.unwrap();
    assert_eq!(experiment.winner, Some(1));
    assert!(experiment.ended_at.is_some());

    app.get("/pages/book")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| html.contains("Dinner is waiting") && !html.contains("Book a table"))
        .equals("modules.feature_flags.experiments.hero.winner", 1);
    app.post("/feature-flags/views")
        .cookie("cms_consent", agreed())
        .json(json!({ "experiment": "hero", "versions": 2 }))
        .await
        .assert_json_path("counted", false);
    app.post(format!("/admin/feature-flags/experiments/{}/winner", experiment.id))
        .acting_as(&manager)
        .json(json!({ "version": 0 }))
        .await
        .assert_invalid(&["version"]);

    assert!(
        AuditLog::query()
            .filter(AuditLog::event.eq("experiment.ended"))
            .first()
            .await?
            .is_some_and(|entry| entry.description.contains("version B"))
    );

    Ok(())
}

#[laravel::test(app = feature_flags_off)]
async fn flags_6_the_module_can_be_switched_off(app: Application) -> laravel::Result<()> {
    create!(FeatureFlag::factory() { key: "everyone", state: "on" }).await?;

    app.get("/admin/feature-flags").acting_as(&admin().await?).await.assert_not_found();
    app.get("/").await.assert_inertia().missing("modules.feature_flags");
    assert!(!cms_module_feature_flags::active("everyone").await?);

    Ok(())
}

fn feature_flags_off() -> Application {
    with_module("feature_flags", false).create()
}

#[laravel::test]
async fn flags_7_an_experiments_goal_is_a_page_link_name_or_form(app: Application) -> laravel::Result<()> {
    let manager = admin().await?;

    for (key, goal) in [("a", "/contact"), ("b", "https://shop.example.com/"), ("c", "booked"), ("d", "form:contact")] {
        app.post("/admin/feature-flags/experiments")
            .acting_as(&manager)
            .json(json!({ "key": key, "name": "Test", "goal": goal }))
            .await
            .assert_redirect();
    }
    for goal in ["contact us", "Booked", "form:", "javascript:alert(1)"] {
        app.post("/admin/feature-flags/experiments")
            .acting_as(&manager)
            .json(json!({ "key": "e", "name": "Test", "goal": goal }))
            .await
            .assert_unprocessable();
    }

    Ok(())
}
