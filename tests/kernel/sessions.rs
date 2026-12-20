//! Overlapping requests on one session keep each other's changes (#135). The kernel's other tests
//! run every request through the same merging store, so sign-in, sign-out and flashed messages are
//! covered there.

use app::support::sessions::merge;
use serde_json::{Map, Value, json};

fn attributes(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(map) => map,
        _ => unreachable!("a JSON object"),
    }
}

/// `stored` after a request that read `read` saves `saved`.
fn merged(stored: Value, read: Value, saved: Value) -> Value {
    let mut stored = attributes(stored);
    merge(&mut stored, &attributes(read), &attributes(saved));
    Value::Object(stored)
}

#[test]
fn a_background_request_that_changed_nothing_keeps_the_saves_toast() {
    let read = json!({ "_token": "t", "_flash": { "new": [], "old": [] } });
    let stored = json!({ "_token": "t", "toast": "Page saved.", "_flash": { "new": ["toast"], "old": [] } });

    assert_eq!(merged(stored.clone(), read.clone(), read), stored);
}

#[test]
fn a_background_request_keeps_the_return_address_another_request_stored() {
    let read = json!({ "_token": "t" });
    let stored = json!({ "_token": "t", "url": { "intended": "/admin/pages/3" } });
    let saved = json!({ "_token": "t", "_previous": { "url": "/admin/pages" } });

    assert_eq!(
        merged(stored, read, saved),
        json!({ "_token": "t", "url": { "intended": "/admin/pages/3" }, "_previous": { "url": "/admin/pages" } })
    );
}

#[test]
fn keys_a_request_removed_are_removed() {
    let read = json!({ "_token": "t", "url": { "intended": "/admin/pages/3" } });
    let stored = json!({ "_token": "t", "url": { "intended": "/admin/pages/3" }, "errors": { "title": ["Taken"] } });
    let saved = json!({ "_token": "t", "url": {} });

    assert_eq!(
        merged(stored, read, saved),
        json!({ "_token": "t", "url": {}, "errors": { "title": ["Taken"] } })
    );
}

#[test]
fn objects_merge_key_by_key_and_the_saving_request_wins_a_key_both_changed() {
    let read = json!({ "theme": "light", "filters": { "status": "draft", "type": "page" } });
    let stored = json!({ "theme": "dark", "filters": { "status": "live", "type": "page" } });
    let saved = json!({ "theme": "system", "filters": { "status": "draft", "type": "post" } });

    assert_eq!(
        merged(stored, read, saved),
        json!({ "theme": "system", "filters": { "status": "live", "type": "post" } })
    );
}
