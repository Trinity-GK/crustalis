//! Editing locks: one editor at a time per page, take-overs, lapsing locks and version checks.

use app::events::PageLockTaken;
use app::models::User;
use cms_module_pages::models::{Page, PageLock, PageRevision, PageTranslation};
use laravel::broadcast;
use laravel::model::create;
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
    app.travel((cms_module_pages::models::LOCK_TTL_SECONDS + 1).seconds());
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

#[laravel::test]
async fn lock_7_two_first_translations_at_once_dont_replace_each_other(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);
    let url = format!("/admin/pages/{}/translations/ja", page.id);
    let new_one = |title: &str| json!({ "title": title, "slug": "uber", "excerpt": "", "body": "Text", "new": true });

    // Both opened the form while there was no Japanese version; the first to save wins.
    app.put(&url)
        .acting_as(&first)
        .json(new_one("First"))
        .await
        .assert_valid(&["version", "lock"]);
    app.put(&url)
        .acting_as(&second)
        .json(new_one("Second"))
        .await
        .assert_invalid(&["version"]);

    let saved = PageTranslation::query()
        .filter(PageTranslation::page_id.eq(page.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(saved.title, "First");

    Ok(())
}

#[laravel::test]
async fn lock_8_translations_keep_revisions_of_their_own(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory() { title: "About" }).await?;
    let editor = editor().await?;
    let url = format!("/admin/pages/{}/translations/ja", page.id);

    app.put(&url)
        .acting_as(&editor)
        .json(translation("Eins", None))
        .await
        .assert_redirect();
    app.put(&url)
        .acting_as(&editor)
        .json(translation("Zwei", None))
        .await
        .assert_redirect();

    // The replaced translation is kept under its language; the original's history is untouched.
    let kept = PageRevision::latest(page.id, "ja", 10).await?;
    assert_eq!(
        kept.iter().map(|revision| revision.title.as_str()).collect::<Vec<_>>(),
        ["Eins"]
    );
    assert!(PageRevision::latest(page.id, "", 10).await?.is_empty());
    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .has_count("revisions", 0)
        .equals("translationRevisions.0.title", "Eins")
        .equals("translationRevisions.0.locale", "ja");

    // Restoring it brings it back to the translation, keeping "Zwei" in turn.
    app.put(format!("/admin/pages/{}/revisions/{}", page.id, kept[0].id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    let translation = PageTranslation::query()
        .filter(PageTranslation::page_id.eq(page.id))
        .first()
        .await?
        .unwrap();
    assert_eq!(translation.title, "Eins");
    assert_eq!(Page::find_or_fail(page.id).await?.title, "About");
    assert_eq!(PageRevision::latest(page.id, "ja", 10).await?[0].title, "Zwei");

    Ok(())
}
