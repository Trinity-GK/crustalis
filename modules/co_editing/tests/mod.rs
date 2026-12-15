//! Co-editing: several people in one page. Starting the shared document, passing changes on,
//! saving from it (with the writer's warning), discarding and pruning.

use app::models::{Role, User};
use app::modules::co_editing::events::{SessionEnded, SessionSaved, SessionUpdated};
use app::modules::co_editing::models::Session;
use app::testing::with_module;
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use cms_module_pages::models::{Page, PageChange};
use laravel::broadcast;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::Value;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{Doc, GetString, ReadTxn, StateVector, Text, Transact, Update};

fn reverb(enabled: bool) -> Application {
    with_module("co_editing", enabled)
        .with_envs([
            ("BROADCAST_CONNECTION", "reverb"),
            ("REVERB_APP_ID", "cms"),
            ("REVERB_APP_KEY", "public-key"),
            ("REVERB_APP_SECRET", "server-secret"),
            ("REVERB_HOST", "reverb"),
            ("REVERB_PUBLIC_URL", "wss://ws.example.com"),
        ])
        .create()
}

fn shared() -> Application {
    reverb(true)
}

fn off() -> Application {
    reverb(false)
}

async fn editor() -> laravel::Result<User> {
    User::factory().editor().with_two_factor().create().await
}

async fn writer() -> laravel::Result<User> {
    create!(Role {
        key: "writer",
        name: "Writer",
        permissions: r#"["admin.access","pages.view","pages.create","pages.edit"]"#,
    })
    .await?;
    User::factory().role("writer").with_two_factor().create().await
}

/// Types `words` into the document's title at `at`, returning just that change.
fn typed(doc: &Doc, at: u32, words: &str) -> Vec<u8> {
    let title = doc.get_or_insert_text("title");
    let before = doc.transact().state_vector();
    title.insert(&mut doc.transact_mut(), at, words);
    doc.transact().encode_state_as_update_v1(&before)
}

fn apply(doc: &Doc, update: &[u8]) {
    doc.transact_mut().apply_update(Update::decode_v1(update).unwrap()).unwrap();
}

fn title(doc: &Doc) -> String {
    doc.get_or_insert_text("title").get_string(&doc.transact())
}

fn bytes(value: &Value) -> Vec<u8> {
    BASE64.decode(value.as_str().unwrap()).unwrap()
}

/// Opens `page`'s session as `user` and starts its document with the title "About", the way the
/// first browser in does. Returns the session id and that browser's document.
async fn start(app: &Application, page: &Page, user: &User) -> laravel::Result<(u64, Doc)> {
    let url = format!("/admin/pages/{}/session", page.id);
    let joined = app.get(&url).acting_as(user).await.assert_ok().json();
    let id = joined["id"].as_u64().unwrap();
    app.post(&url)
        .acting_as(user)
        .json(json!({}))
        .await
        .assert_json_path("claimed", true);

    let doc = Doc::with_client_id(1);
    let seed = typed(&doc, 0, "About");
    app.put(&url)
        .acting_as(user)
        .json(json!({ "id": id, "seed": BASE64.encode(seed), "version": page.updated_at }))
        .await
        .assert_ok();
    Ok((id, doc))
}

async fn send(app: &Application, page: &Page, user: &User, id: u64, update: &[u8]) -> TestResponse {
    app.post(format!("/admin/pages/{}/session/updates", page.id))
        .acting_as(user)
        .json(json!({ "id": id, "update": BASE64.encode(update) }))
        .await
}

fn save(title: &str, status: &str, session: u64, publish_anyway: bool) -> Value {
    json!({
        "title": title, "slug": "about", "excerpt": "", "body": "Body", "status": status,
        "session": session, "publish_anyway": publish_anyway,
    })
}

#[laravel::test(app = shared)]
async fn co_editing_1_pages_are_shared_instead_of_locked(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let post = Page::factory().post().create().await?;
    let editor = editor().await?;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("session.module", "co_editing")
        .equals("session.data.url", format!("/admin/pages/{}/session", page.id))
        .equals("lock", json!(null));

    // Only pages are shared for now: other content types keep their lock.
    app.get(format!("/admin/pages/{}/session", post.id))
        .acting_as(&editor)
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test(app = off)]
async fn co_editing_1_off_every_page_keeps_its_lock(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor().await?)
        .await
        .assert_inertia()
        .equals("session", json!(null))
        .equals("lock.held", true);

    Ok(())
}

#[laravel::test]
async fn co_editing_1_without_live_updates_pages_keep_their_lock(app: Application) -> laravel::Result<()> {
    let page = Page::factory().create().await?;

    app.get(format!("/admin/pages/{}/edit", page.id))
        .acting_as(&editor().await?)
        .await
        .assert_inertia()
        .equals("session", json!(null))
        .equals("lock.held", true);

    Ok(())
}

#[laravel::test(app = shared)]
async fn co_editing_2_the_first_editor_in_starts_the_document(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);
    let url = format!("/admin/pages/{}/session", page.id);

    let joined = app.get(&url).acting_as(&first).await.assert_ok().json();
    assert_eq!(joined["seeded"], false);
    let id = joined["id"].as_u64().unwrap();

    app.post(&url)
        .acting_as(&first)
        .json(json!({}))
        .await
        .assert_json_path("claimed", true);
    // The second waits while the first starts it, and can't send a start of their own.
    app.post(&url)
        .acting_as(&second)
        .json(json!({}))
        .await
        .assert_json_path("claimed", false);
    app.get(&url)
        .acting_as(&second)
        .await
        .assert_json_path("starting", true)
        .assert_json_path("seeded", false);

    let doc = Doc::with_client_id(1);
    let seed = BASE64.encode(typed(&doc, 0, "About"));
    app.put(&url)
        .acting_as(&second)
        .json(json!({ "id": id, "seed": seed, "version": page.updated_at }))
        .await
        .assert_status(409);

    // Made from a version that's no longer the saved one: refused.
    app.put(&url)
        .acting_as(&first)
        .json(json!({ "id": id, "seed": seed, "version": "2020-01-01T00:00:00Z" }))
        .await
        .assert_invalid(&["version"]);
    app.put(&url)
        .acting_as(&first)
        .json(json!({ "id": id, "seed": BASE64.encode([0xff, 0xff, 0xff]), "version": page.updated_at }))
        .await
        .assert_invalid(&["seed"]);

    app.put(&url)
        .acting_as(&first)
        .json(json!({ "id": id, "seed": seed, "version": page.updated_at }))
        .await
        .assert_ok();

    let joined = app.get(&url).acting_as(&second).await.assert_ok().json();
    assert_eq!(joined["seeded"], true);
    assert_eq!(joined["starting"], false);
    assert_eq!(joined["changed"], false);
    let theirs = Doc::with_client_id(2);
    apply(&theirs, &bytes(&joined["update"]));
    assert_eq!(title(&theirs), "About");

    Ok(())
}

#[laravel::test(app = shared)]
async fn co_editing_2_a_page_open_on_its_own_isnt_shared_until_they_leave(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);
    let url = format!("/admin/pages/{}/session", page.id);

    // Someone whose browser fell back to the lock (an older tab, say) holds it.
    app.post(format!("/admin/pages/{}/lock", page.id))
        .acting_as(&first)
        .json(json!({}))
        .await
        .assert_ok();

    app.get(&url)
        .acting_as(&second)
        .await
        .assert_json_path("lockedBy", first.name.as_str());
    app.post(&url)
        .acting_as(&second)
        .json(json!({}))
        .await
        .assert_invalid(&["lock"]);

    Ok(())
}

#[laravel::test(app = shared)]
async fn co_editing_3_changes_are_kept_and_passed_on(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);
    let (id, mine) = start(&app, &page, &first).await?;
    let url = format!("/admin/pages/{}/session", page.id);

    let theirs = Doc::with_client_id(2);
    apply(&theirs, &bytes(&app.get(&url).acting_as(&second).await.json()["update"]));
    let change = typed(&theirs, 5, " us");
    send(&app, &page, &second, id, &change).await.assert_ok();

    broadcasts.assert_broadcasted_where::<SessionUpdated>(|event| {
        event.channels == [format!("presence-pages.{}", page.id)]
            && event.payload["session"] == id
            && event.payload["update"] == BASE64.encode(&change)
    });

    // A browser that missed it gets just what it lacks, by its state vector.
    let vector = BASE64.encode(mine.transact().state_vector().encode_v1());
    let caught_up = app
        .get(format!("{url}?vector={}", urlencode(&vector)))
        .acting_as(&first)
        .await
        .assert_ok()
        .json();
    apply(&mine, &bytes(&caught_up["update"]));
    assert_eq!(title(&mine), "About us");
    assert_eq!(caught_up["unsaved"], json!([second.name]));
    // The server's own vector tells the browser what to send it back.
    assert!(StateVector::decode_v1(&bytes(&caught_up["vector"])).is_ok());

    Ok(())
}

fn urlencode(text: &str) -> String {
    text.replace('+', "%2B").replace('/', "%2F").replace('=', "%3D")
}

#[laravel::test(app = shared)]
async fn co_editing_3_broken_big_and_unwelcome_changes_are_refused(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let editor = editor().await?;
    let (id, doc) = start(&app, &page, &editor).await?;

    send(&app, &page, &editor, id, &[0xff, 0xff, 0xff])
        .await
        .assert_invalid(&["update"]);
    let huge = typed(&doc, 0, &"x".repeat(300_000));
    send(&app, &page, &editor, id, &huge).await.assert_invalid(&["update"]);
    // A session discarded meanwhile.
    send(&app, &page, &editor, id + 1, &typed(&doc, 0, "Hi"))
        .await
        .assert_status(409);

    let reader = User::factory().create().await?;
    send(&app, &page, &reader, id, &typed(&doc, 0, "Hi")).await.assert_status(403);
    app.get(format!("/admin/pages/{}/session", page.id))
        .acting_as(&reader)
        .await
        .assert_status(403);

    Ok(())
}

#[laravel::test(app = shared)]
async fn co_editing_4_publishing_while_a_writer_works_warns_first(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let page = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let (writer, publisher) = (writer().await?, editor().await?);
    let (id, doc) = start(&app, &page, &publisher).await?;
    send(&app, &page, &writer, id, &typed(&doc, 5, " us")).await.assert_ok();

    app.get(format!("/admin/pages/{}/session", page.id))
        .acting_as(&publisher)
        .await
        .assert_json_path("writers", json!([writer.name]));

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&publisher)
        .json(save("About us", "published", id, false))
        .await
        .assert_invalid(&["publish_anyway"]);
    assert_eq!(Page::find(page.id).await?.unwrap().title, "About");

    // Told who's working in it, the publisher goes ahead.
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&publisher)
        .json(save("About us", "published", id, true))
        .await
        .assert_redirect();

    assert_eq!(Page::find(page.id).await?.unwrap().title, "About us");
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "co_editing.approved", "actor_id": publisher.id }),
    )
    .await;
    app.assert_database_has("audit_logs", json!({ "event": "co_editing.saved", "actor_id": publisher.id }))
        .await;
    broadcasts.assert_broadcasted_where::<SessionSaved>(|event| {
        event.payload["session"] == id && event.payload["proposed"] == false
    });

    // The writer's changes are live now: the next save doesn't warn.
    app.get(format!("/admin/pages/{}/session", page.id))
        .acting_as(&publisher)
        .await
        .assert_json_path("writers", json!([]))
        .assert_json_path("changed", false);
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&publisher)
        .json(save("About us", "published", id, false))
        .await
        .assert_redirect();

    Ok(())
}

/// The server can't read the document a browser starts the session with, so a writer who starts it
/// counts as having changed it: they could have sent something other than the saved page.
#[laravel::test(app = shared)]
async fn co_editing_4_a_writer_who_starts_the_document_counts_as_a_writer(app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let (writer, publisher) = (writer().await?, editor().await?);
    let (id, _) = start(&app, &page, &writer).await?;

    app.get(format!("/admin/pages/{}/session", page.id))
        .acting_as(&publisher)
        .await
        .assert_json_path("writers", json!([writer.name]));
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&publisher)
        .json(save("About", "published", id, false))
        .await
        .assert_invalid(&["publish_anyway"]);

    Ok(())
}

#[laravel::test(app = shared)]
async fn co_editing_4_a_writers_save_waits_for_approval(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let page = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let (writer, publisher) = (writer().await?, editor().await?);
    let (id, doc) = start(&app, &page, &publisher).await?;
    send(&app, &page, &writer, id, &typed(&doc, 5, " us")).await.assert_ok();

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&writer)
        .json(save("About us", "published", id, false))
        .await
        .assert_redirect();

    assert_eq!(Page::find(page.id).await?.unwrap().title, "About");
    let change = PageChange::first_where(PageChange::page_id.eq(page.id)).await?.unwrap();
    assert_eq!(change.title, "About us");
    broadcasts.assert_broadcasted_where::<SessionSaved>(|event| event.payload["proposed"] == true);

    // Still waiting for approval, so publishing from the session still warns.
    let joined = app
        .get(format!("/admin/pages/{}/session", page.id))
        .acting_as(&publisher)
        .await
        .json();
    assert_eq!(joined["writers"], json!([writer.name]));
    assert_eq!(joined["unsaved"], json!([]));
    assert_eq!(joined["changed"], false);

    Ok(())
}

#[laravel::test(app = shared)]
async fn co_editing_5_saves_from_elsewhere_are_noticed(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let editor = editor().await?;
    let (id, _) = start(&app, &page, &editor).await?;
    let url = format!("/admin/pages/{}/session", page.id);

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(save("Saved together", "draft", id, false))
        .await
        .assert_redirect();
    let saved = Page::find(page.id).await?.unwrap();
    app.get(&url)
        .acting_as(&editor)
        .await
        .assert_json_path("base", serde_json::to_value(saved.updated_at)?)
        .assert_json_path("changed", false);

    // Saved some other way (an import, the API, a restore): the session's next save is refused.
    app.travel(5_i64.seconds());
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(json!({
            "title": "Elsewhere", "slug": "about", "excerpt": "", "body": "Body", "status": "draft",
            "version": saved.updated_at,
        }))
        .await
        .assert_redirect();
    app.get(&url).acting_as(&editor).await.assert_json_path("changed", true);
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .json(save("Saved together", "draft", id, false))
        .await
        .assert_invalid(&["version"]);

    Ok(())
}

#[laravel::test(app = shared)]
async fn co_editing_6_discarding_starts_everyone_again_from_the_saved_page(app: Application) -> laravel::Result<()> {
    let broadcasts = broadcast::fake();
    let page = Page::factory().create().await?;
    let (first, second) = (editor().await?, editor().await?);
    let (id, doc) = start(&app, &page, &first).await?;
    send(&app, &page, &second, id, &typed(&doc, 5, " us")).await.assert_ok();
    let url = format!("/admin/pages/{}/session", page.id);

    app.delete(&url)
        .acting_as(&first)
        .json(json!({ "id": id }))
        .await
        .assert_json_path("claimed", true);

    broadcasts.assert_broadcasted_where::<SessionEnded>(|event| {
        event.payload["session"] == id && event.payload["by"] == first.name.as_str()
    });
    app.assert_database_has("audit_logs", json!({ "event": "co_editing.discarded", "actor_id": first.id }))
        .await;
    // Saving from the ended session is refused; the page starts afresh.
    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&second)
        .json(save("About us", "draft", id, false))
        .await
        .assert_invalid(&["session"]);
    let joined = app.get(&url).acting_as(&second).await.json();
    assert_ne!(joined["id"], id);
    assert_eq!(joined["seeded"], false);

    Ok(())
}

#[laravel::test(app = shared)]
async fn co_editing_7_sessions_unchanged_for_14_days_are_deleted(app: Application) -> laravel::Result<()> {
    let _broadcasts = broadcast::fake();
    let (old, recent) = (Page::factory().create().await?, Page::factory().create().await?);
    let editor = editor().await?;
    start(&app, &old, &editor).await?;

    app.travel(15_i64.days());
    start(&app, &recent, &editor).await?;
    app.command("co_editing:prune")
        .await
        .assert_error_output_contains("Deleted 1 editing session(s)");

    let left: Vec<u64> = Session::query().get().await?.iter().map(|session| session.page_id).collect();
    assert_eq!(left, [recent.id]);

    Ok(())
}

#[laravel::test]
async fn co_editing_audit_entries_are_translated(_app: Application) {
    for description in [
        "Discarded unsaved changes to “About”",
        "Published changes by Wren to “About”",
        "Saved “About” from a shared session",
        "Saved “About” with Wren",
        "Sent changes to “About” from a shared session",
        "Sent changes to “About” with Wren",
    ] {
        let translated = app::support::i18n::translate("ja", description);
        assert_ne!(translated, description, "no Japanese pattern for “{description}”");
    }
}
