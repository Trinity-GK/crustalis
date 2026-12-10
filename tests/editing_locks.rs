//! Editing locks: one editor at a time per page, take-overs, lapsing locks and version checks.

use app::events::PageLockTaken;
use app::models::{Page, PageLock, PageTranslation, User};
use laravel::broadcast;
use laravel::testing::prelude::*;

fn edits(title: &str, version: Option<serde_json::Value>) -> serde_json::Value {
    json!({ "title": title, "slug": "about", "excerpt": "", "body": "Body", "status": "draft", "version": version })
}

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

#[laravel::test]
async fn lock_1_opening_the_editor_claims_the_page(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&first)
        .await
        .assert_inertia()
        .equals("lock.held", true);

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&second)
        .await
        .assert_inertia()
        .equals("lock.held", false)
        .equals("lock.holder.name", first.name.as_str());

    Ok(())
}

#[laravel::test]
async fn lock_2_a_second_editor_cannot_save_until_they_take_over(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);
    let lock = format!("/admin/pages/{}/lock", page.id);

    app.post(&lock)
        .acting_as(&first)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("held", true);
    app.post(&lock)
        .acting_as(&second)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("held", false)
        .assert_json_path("holder.id", first.id);

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&second)
        .json(edits("Second", None))
        .await
        .assert_invalid(&["lock"]);

    app.post(&lock)
        .acting_as(&second)
        .json(json!({ "take_over": true }))
        .await
        .assert_ok()
        .assert_json_path("held", true);

    broadcasts.assert_broadcasted_where::<PageLockTaken>(|event| {
        event.channels == [format!("presence-pages.{}", page.id)]
            && event.payload["from"] == first.id
            && event.payload["by"] == second.name.as_str()
    });

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&second)
        .json(edits("Second", None))
        .await
        .assert_redirect();

    // The first editor's form is now read-only; a save from it is refused.
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&first)
        .json(edits("First", None))
        .await
        .assert_invalid(&["lock"]);

    Ok(())
}

#[laravel::test]
async fn lock_3_locks_lapse_when_the_editor_leaves_or_goes_idle(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);
    let lock = format!("/admin/pages/{}/lock", page.id);

    app.post(&lock).acting_as(&first).json(json!({})).await.assert_ok();
    app.delete(&lock).acting_as(&first).await.assert_ok();
    app.post(&lock)
        .acting_as(&second)
        .json(json!({}))
        .await
        .assert_json_path("held", true);

    // No heartbeat for longer than the TTL: the lock lapses and anyone may claim it.
    app.travel((app::models::LOCK_TTL_SECONDS + 1).seconds());
    app.post(&lock)
        .acting_as(&first)
        .json(json!({}))
        .await
        .assert_json_path("held", true);

    // Releasing someone else's lock does nothing.
    app.delete(&lock).acting_as(&second).await.assert_ok();
    assert_eq!(
        PageLock::first_where(PageLock::page_id.eq(page.id))
            .await?
            .map(|l| l.user_id),
        Some(first.id)
    );

    Ok(())
}

#[laravel::test]
async fn lock_4_saving_over_a_newer_version_is_refused(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let user = editor().await?;
    let loaded = serde_json::to_value(page.updated_at)?;

    app.travel(2.seconds());
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(edits("One", Some(loaded.clone())))
        .await
        .assert_redirect()
        .assert_valid(&["version", "lock"]);

    // The same stale version again: someone (here, the same form in another tab) saved since.
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&user)
        .json(edits("Two", Some(loaded)))
        .await
        .assert_invalid(&["version"]);

    assert_eq!(Page::find_or_fail(page.id).await?.title, "One");

    Ok(())
}

#[laravel::test]
async fn lock_5_only_people_who_may_edit_the_page_can_lock_it(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let customer = User::factory().create().await?;
    let lock = format!("/admin/pages/{}/lock", page.id);

    app.post(&lock)
        .acting_as(&customer)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.post(&lock).json(json!({})).await.assert_status(401);
    assert!(PageLock::first_where(PageLock::page_id.eq(page.id)).await?.is_none());

    Ok(())
}

fn translation(title: &str, version: Option<serde_json::Value>) -> serde_json::Value {
    json!({ "title": title, "slug": "uber", "excerpt": "", "body": "Text", "version": version })
}

#[laravel::test]
async fn lock_6_translations_are_saved_under_the_same_rules(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);
    let url = format!("/admin/pages/{}/translations/ja", page.id);

    app.put(&url)
        .acting_as(&first)
        .json(translation("One", None))
        .await
        .assert_redirect()
        .assert_valid(&["version", "lock"]);
    let saved = PageTranslation::query()
        .filter(PageTranslation::page_id.eq(page.id))
        .first()
        .await?
        .expect("it was saved");
    let loaded = serde_json::to_value(saved.updated_at)?;

    app.travel(2.seconds());
    app.put(&url)
        .acting_as(&first)
        .json(translation("Two", Some(loaded.clone())))
        .await
        .assert_valid(&["version", "lock"]);
    // The form that loaded "One" is out of date now.
    app.put(&url)
        .acting_as(&first)
        .json(translation("Three", Some(loaded)))
        .await
        .assert_invalid(&["version"]);

    // While someone else holds the page, nobody else saves its translations.
    app.post(format!("/admin/pages/{}/lock", page.id))
        .acting_as(&first)
        .json(json!({}))
        .await
        .assert_ok();
    app.put(&url)
        .acting_as(&second)
        .json(translation("Four", None))
        .await
        .assert_invalid(&["lock"]);

    assert_eq!(saved.fresh().await?.unwrap().title, "Two");

    Ok(())
}
