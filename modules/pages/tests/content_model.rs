//! Content types defined in the admin (Admin → Content model, `support::content_model`).

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::models::{AuditLog, Site, User};
use cms_module_pages::models::{ContentModel, Page};
use cms_module_pages::support::content_model::ICONS;
use cms_module_pages::support::content_model::RESERVED_PREFIXES;
use cms_module_pages::support::content_types;
use app::testing::staff_with;
use app::testing::sudo;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

fn faq() -> serde_json::Value {
    json!({
        "key": "faq",
        "singular": "Question",
        "plural": "Questions",
        "prefix": "questions",
        "icon": "i-lucide-circle-help",
        "fields": [
            { "key": "answer", "label": "Answer", "kind": "markdown", "max": 5000, "required": true },
            { "key": "topic", "label": "Topic", "kind": "choice", "options": [["billing", "Billing"], ["shipping", "Shipping"]] },
            { "key": "links", "label": "Links", "kind": "group", "max": 5, "fields": [
                { "key": "title", "label": "Title", "kind": "text", "max": 80, "required": true },
                { "key": "url", "label": "Address", "kind": "link" },
            ] },
        ],
    })
}

fn question(slug: &str) -> serde_json::Value {
    json!({
        "title": "How long does shipping take?",
        "slug": slug,
        "body": "It depends.",
        "status": "published",
        "fields": {
            "answer": "Two to **five** days.",
            "topic": "shipping",
            "links": [{ "title": "Rates", "url": "/pages/rates" }],
        },
    })
}

/// TYPE-9: a type defined in the admin gets an editor, permissions and site addresses like a
/// declared one, and its fields are checked and shown the same way.
#[cfg(module = "admin")]
#[laravel::test]
async fn type_9_a_defined_type_works_like_a_declared_one(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.post("/admin/content-model")
        .acting_as(&admin)
        .json(faq())
        .await
        .assert_redirect_to("/admin/content-model");

    let kind = content_types::find("faq").expect("the type is served");
    assert_eq!(kind.prefix, "questions");
    assert_eq!(kind.fields.len(), 3);
    assert!(
        AuditLog::query()
            .get()
            .await?
            .iter()
            .any(|entry| entry.event == "content_type.created")
    );

    // The sidebar lists it, and its editor checks its fields.
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("modules.pages.content_types", |kinds: Vec<serde_json::Value>| {
            kinds.iter().any(|kind| kind["key"] == "faq")
        });
    let mut unanswered = question("shipping-time");
    unanswered["fields"]["answer"] = json!("");
    app.post("/admin/content/faq")
        .acting_as(&admin)
        .json(unanswered)
        .await
        .assert_invalid(&["fields.answer"]);
    app.post("/admin/content/faq")
        .acting_as(&admin)
        .json(question("shipping-time"))
        .await
        .assert_redirect_contains("/admin/content/faq/");

    // The site lists and shows it at its own address, in every language.
    app.get("/questions")
        .await
        .assert_ok()
        .assert_see("How long does shipping take?");
    app.get("/questions/shipping-time").await.assert_inertia().satisfies(
        "typeFields",
        |fields: Vec<serde_json::Value>| {
            fields
                .iter()
                .any(|field| field["key"] == "topic" && field["value"] == "Shipping")
                && fields
                    .iter()
                    .any(|field| field["key"] == "links" && field["kind"] == "group")
        },
    );
    app.get("/pages/shipping-time")
        .await
        .assert_redirect_to("/questions/shipping-time");
    let item = Page::first_where(Page::slug.eq("shipping-time")).await?.unwrap();
    app.put(format!("/admin/pages/{}/translations/ja", item.id))
        .acting_as(&admin)
        .json(json!({ "title": "配送の日数", "slug": "haiso", "body": "場合によります。" }))
        .await
        .assert_redirect();
    app.get("/ja/questions/haiso")
        .await
        .assert_ok()
        .assert_see("配送の日数");
    app.get("/questions/nothing-here").await.assert_not_found();
    app.get("/answers").await.assert_not_found();

    // A stored value is checked again when shown: one that isn't a safe address isn't a link.
    let mut item = item;
    laravel::model::update!(item {
        fields: Some(
            json!({ "answer": "It depends.", "links": [{ "title": "Rates", "url": "javascript:alert(1)" }] })
                .to_string()
        ),
    })
    .await?;
    app.get("/questions/shipping-time")
        .await
        .assert_inertia()
        .satisfies("typeFields", |fields: Vec<serde_json::Value>| {
            !serde_json::Value::from(fields).to_string().contains("javascript:")
        });

    Ok(())
}

/// TYPE-10: a definition only uses the field kinds the CMS has, within limits, and can't take an
/// address or key the site already uses.
#[cfg(module = "admin")]
#[laravel::test]
async fn type_10_definitions_are_checked(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let refused = |change: fn(&mut serde_json::Value), key: &'static str| {
        let mut definition = faq();
        change(&mut definition);
        let request = app.post("/admin/content-model").acting_as(&admin).json(definition);
        async move {
            request.await.assert_invalid(&[key]);
        }
    };

    refused(|d| d["key"] = json!("Faq!"), "key").await;
    refused(|d| d["key"] = json!("post"), "key").await;
    refused(|d| d["prefix"] = json!("blog"), "prefix").await;
    refused(|d| d["prefix"] = json!("admin"), "prefix").await;
    refused(|d| d["prefix"] = json!("pt-br"), "prefix").await;
    refused(|d| d["prefix"] = json!("q"), "prefix").await;
    refused(|d| d["icon"] = json!("i-lucide-skull"), "icon").await;
    refused(|d| d["fields"][0]["key"] = json!("Answer"), "fields.0.key").await;
    refused(|d| d["fields"][1]["key"] = json!("answer"), "fields.1.key").await;
    refused(|d| d["fields"][0]["max"] = json!(0), "fields.0.max").await;
    refused(|d| d["fields"][1]["options"] = json!([]), "fields.1.options").await;
    refused(|d| d["fields"][0]["label"] = json!("two\nlines"), "fields.0.label").await;
    refused(|d| d["fields"][0]["kind"] = json!("script"), "fields.0.kind").await;
    refused(
        |d| {
            d["fields"][2]["fields"][0] =
                json!({ "key": "inner", "label": "Inner", "kind": "group", "max": 2, "fields": [] })
        },
        "fields.2.fields.0.kind",
    )
    .await;
    refused(
        |d| {
            d["fields"][1] =
                json!({ "key": "see", "label": "See", "kind": "reference", "types": ["nope"], "many": true })
        },
        "fields.1.types",
    )
    .await;

    // A reference may point to this type itself and to any other type of the site.
    let mut related = faq();
    related["fields"][1] =
        json!({ "key": "see", "label": "See also", "kind": "reference", "types": ["faq", "post"], "many": true });
    app.post("/admin/content-model")
        .acting_as(&admin)
        .json(related)
        .await
        .assert_redirect_to("/admin/content-model");

    // Another type can't take the same key or address.
    let mut twin = faq();
    twin["key"] = json!("faq_two");
    app.post("/admin/content-model")
        .acting_as(&admin)
        .json(twin)
        .await
        .assert_invalid(&["prefix"]);

    Ok(())
}

/// TYPE-11: a type's key never changes, its address only while it has no items, and it can only be
/// removed once its items are gone, trashed ones included.
#[cfg(module = "admin")]
#[laravel::test]
async fn type_11_items_pin_a_type_down(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.post("/admin/content-model").acting_as(&admin).json(faq()).await;
    let row = ContentModel::first_where(ContentModel::key.eq("faq")).await?.unwrap();
    let update = |definition: serde_json::Value| {
        app.put(format!("/admin/content-model/{}", row.id))
            .acting_as(&admin)
            .json(definition)
    };

    let mut renamed = faq();
    renamed["key"] = json!("questions");
    update(renamed).await.assert_invalid(&["key"]);

    // Without items the address may change; the type answers at the new one at once.
    let mut moved = faq();
    moved["prefix"] = json!("help");
    update(moved.clone()).await.assert_redirect_to("/admin/content-model");
    assert_eq!(content_types::find("faq").unwrap().prefix, "help");

    app.post("/admin/content/faq")
        .acting_as(&admin)
        .json(question("returns"))
        .await
        .assert_redirect();
    app.get("/help/returns").await.assert_ok();

    moved["prefix"] = json!("support");
    update(moved.clone()).await.assert_invalid(&["prefix"]);

    // Fields may change while it has items; labels and limits apply to new saves.
    moved["prefix"] = json!("help");
    moved["fields"][0]["label"] = json!("Short answer");
    update(moved).await.assert_redirect_to("/admin/content-model");
    assert_eq!(content_types::find("faq").unwrap().fields[0].label, "Short answer");

    let item = Page::first_where(Page::slug.eq("returns")).await?.unwrap();
    app.delete(format!("/admin/content/faq/{}", item.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    app.delete(format!("/admin/content-model/{}", row.id))
        .acting_as(&admin)
        .await
        .assert_invalid(&["content_type"]);
    assert!(content_types::find("faq").is_some());

    Page::find(item.id).await?.unwrap().delete().await?;
    app.delete(format!("/admin/content-model/{}", row.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/content-model");
    assert!(content_types::find("faq").is_none());
    app.get("/help").await.assert_not_found();

    Ok(())
}

/// TYPE-12: defining types takes `content_model.manage`; each defined type has its own five
/// permissions, which the roles editor lists.
#[cfg(module = "admin")]
#[laravel::test]
async fn type_12_defined_types_have_permissions(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let editor = staff_with(&["admin.access", "pages.view"]).await?;
    app.get("/admin/content-model")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.post("/admin/content-model")
        .acting_as(&editor)
        .json(faq())
        .await
        .assert_forbidden();

    app.post("/admin/content-model").acting_as(&admin).json(faq()).await;
    app.get("/admin/content/faq")
        .acting_as(&editor)
        .await
        .assert_forbidden();

    let reader = staff_with(&["admin.access", "content.faq.view"]).await?;
    app.get("/admin/content/faq").acting_as(&reader).await.assert_ok();
    app.get("/admin/content/faq/create")
        .acting_as(&reader)
        .await
        .assert_forbidden();

    let manager = staff_with(&["admin.access", "content_model.manage"]).await?;
    app.get("/admin/content-model").acting_as(&manager).await.assert_ok();

    #[cfg(module = "accounts")]
    app.get("/admin/roles/create")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .satisfies("permissions", |options: Vec<serde_json::Value>| {
            options.iter().any(|option| {
                option["key"] == "content.faq.publish"
                    && option["label"] == "Publish and unpublish Questions"
                    && option["module"] == "Content types"
            })
        });

    Ok(())
}

/// TYPE-12: the roles editor names a defined type's permissions in the viewer's language.
#[cfg(all(module = "accounts", module = "admin"))]
#[laravel::test]
async fn type_12_type_permissions_are_named_in_the_viewers_language(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    app.post("/admin/content-model").acting_as(&admin).json(faq()).await;

    app.get("/admin/roles/create")
        .acting_as(&admin)
        .with_session(sudo())
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .satisfies("permissions", |options: Vec<serde_json::Value>| {
            options.iter().any(|option| {
                option["key"] == "content.faq.publish"
                    && option["label"] == "Questionsの公開・非公開"
                    && option["module"] == "コンテンツタイプ"
            })
        });

    Ok(())
}

/// No defined type can be hidden behind one of the site's own routes: every first path segment the
/// app routes is a reserved prefix.
#[laravel::test]
async fn type_10_reserved_prefixes_cover_every_route(app: Application) {
    let mut missing = Vec::new();
    for route in app.routes().iter() {
        let first = route.uri.trim_start_matches('/').split('/').next().unwrap_or_default();
        // A module's type's own address is refused as another type's.
        let a_type = content_types::declared().iter().any(|kind| kind.prefix == first);
        if first.is_empty() || first.starts_with('{') || a_type {
            continue;
        }
        if !RESERVED_PREFIXES.contains(&first) && !missing.contains(&first.to_owned()) {
            missing.push(first.to_owned());
        }
    }
    assert!(missing.is_empty(), "add these to RESERVED_PREFIXES: {missing:?}");
}

/// TYPE-12: an assistant defines and removes types through the same checks, with
/// `content_model.manage`.
#[laravel::test]
async fn type_12_ai_tools_define_types(_app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let config = laravel::config();
    let call = |user: &User, name: &'static str, args: serde_json::Value| {
        let (user, config) = (user.clone(), config.clone());
        async move { app::tools::call(&user, &config, true, name, args).await }
    };

    let added = call(&admin, "content_types_define", faq()).await.unwrap();
    assert_eq!(added["result"], "added");
    assert_eq!(added["address"], "/questions");
    let overview = call(&admin, "site_overview", json!({})).await.unwrap();
    assert!(
        overview["content_types"]
            .as_array()
            .unwrap()
            .iter()
            .any(|kind| kind["key"] == "faq")
    );

    let mut clashing = faq();
    clashing["prefix"] = json!("blog");
    let refused = call(&admin, "content_types_define", clashing).await.unwrap_err();
    assert!(refused.contains("prefix"), "{refused}");

    let created = call(
        &admin,
        "content_create",
        json!({ "type": "faq", "title": "Returns", "body": "Within 30 days.", "fields": { "answer": "Yes." } }),
    )
    .await
    .unwrap();
    assert_eq!(created["created"]["type"], "faq");
    assert_eq!(created["created"]["path"], "/questions/returns");
    assert!(
        call(&admin, "content_types_remove", json!({ "key": "faq" }))
            .await
            .is_err()
    );

    let writer = staff_with(&["admin.access", "pages.view"]).await?;
    assert!(call(&writer, "content_types_define", faq()).await.is_err());

    Ok(())
}

/// The form offers the icons the server accepts, and naming them in TypeScript bundles them.
#[test]
fn the_icon_lists_match() {
    let script = std::fs::read_to_string("modules/pages/resources/js/admin/lib/content-icons.ts").unwrap();
    let listed: Vec<&str> = script
        .lines()
        .filter_map(|line| line.trim().strip_prefix('\'')?.split('\'').next())
        .collect();
    assert_eq!(listed, ICONS);
}

/// TYPE-9: each site defines its own types; another site has neither the type nor its addresses.
#[cfg(module = "admin")]
#[laravel::test]
async fn type_9_defined_types_belong_to_their_site(app: Application) -> laravel::Result<()> {
    let shop = create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    let admin = admin().await?;
    app.post("/admin/content-model")
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(faq())
        .await
        .assert_redirect_to("/admin/content-model");
    app.post("/admin/content/faq")
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(question("returns"))
        .await
        .assert_redirect();

    app.get("/questions/returns")
        .header("host", "shop.test")
        .await
        .assert_ok();
    app.get("/questions/returns").await.assert_not_found();
    app.get("/admin/content/faq").acting_as(&admin).await.assert_not_found();
    app.get("/admin/content-model")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("types", json!([]));

    // The main site may use the same key and address for a type of its own.
    app.post("/admin/content-model")
        .acting_as(&admin)
        .json(faq())
        .await
        .assert_redirect_to("/admin/content-model");

    Ok(())
}
