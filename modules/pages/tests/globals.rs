//! Globals defined in Admin → Content model and filled in under Admin → Globals (`support::globals`).

// Without the admin module its screens' tests are left out, and the helpers they share with the
// others go unused.
#![cfg_attr(not(module = "admin"), allow(unused_imports, dead_code))]

use app::models::{AuditLog, Site, User};
use cms_module_pages::models::ContentGlobal;
use app::testing::staff_with;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

fn company() -> serde_json::Value {
    json!({
        "key": "company",
        "name": "Company details",
        "fields": [
            { "key": "phone", "label": "Phone", "kind": "text", "max": 40, "required": true },
            { "key": "hours", "label": "Opening hours", "kind": "markdown", "max": 2000 },
            { "key": "region", "label": "Region", "kind": "choice", "options": [["eu", "Europe"], ["jp", "Japan"]] },
            { "key": "offices", "label": "Offices", "kind": "group", "max": 5, "fields": [
                { "key": "city", "label": "City", "kind": "text", "max": 60, "required": true },
            ] },
        ],
    })
}

async fn defined(app: &Application, admin: &User) -> laravel::Result<ContentGlobal> {
    app.post("/admin/content-model/globals")
        .acting_as(admin)
        .json(company())
        .await
        .assert_redirect_to("/admin/content-model");
    Ok(ContentGlobal::first_where(ContentGlobal::key.eq("company"))
        .await?
        .unwrap())
}

fn values() -> serde_json::Value {
    json!({ "fields": {
        "phone": "+31 20 123 4567",
        "hours": "Weekdays, **9 to 5**.",
        "region": "eu",
        "offices": [{ "city": "Amsterdam" }, { "city": "" }],
    } })
}

/// TYPE-13: a global's values are checked like an item's fields and every site page gets them,
/// shown the same way, as `globals.{key}.{field}`.
#[cfg(module = "admin")]
#[laravel::test]
async fn type_13_globals_reach_every_site_page(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let global = defined(&app, &admin).await?;
    let editor = staff_with(&["admin.access", "globals.edit"]).await?;

    app.get("/admin/globals")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .satisfies("definedGlobals", |globals: Vec<serde_json::Value>| {
            globals.len() == 1 && globals[0]["filled"] == 0
        });
    app.put(format!("/admin/globals/{}", global.id))
        .acting_as(&editor)
        .json(json!({ "fields": { "phone": "", "colour": "red" } }))
        .await
        .assert_invalid(&["fields.phone", "fields.colour"]);
    app.put(format!("/admin/globals/{}", global.id))
        .acting_as(&editor)
        .json(values())
        .await
        .assert_redirect_to(format!("/admin/globals/{}/edit", global.id));

    app.get("/")
        .await
        .assert_inertia()
        .satisfies("modules.pages.globals", |globals: serde_json::Value| {
            let company = &globals["company"];
            company["phone"] == "+31 20 123 4567"
                && company["hours"]
                    .as_str()
                    .is_some_and(|html| html.contains("<strong>9 to 5</strong>"))
                && company["region"] == "Europe"
                && company["offices"] == json!([{ "city": "Amsterdam" }])
        });
    assert!(
        AuditLog::query()
            .get()
            .await?
            .iter()
            .any(|entry| entry.event == "global.saved")
    );

    Ok(())
}

/// TYPE-14: each other language has its own copy of a global's text fields; the rest is shared,
/// and a field left empty shows the original's. Visitors get the language the site speaks to them in.
#[cfg(module = "admin")]
#[laravel::test]
async fn type_14_globals_are_translated(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let global = defined(&app, &admin).await?;
    app.put(format!("/admin/globals/{}", global.id))
        .acting_as(&admin)
        .json(values())
        .await
        .assert_redirect();

    app.put(format!("/admin/globals/{}", global.id))
        .acting_as(&admin)
        .json(json!({ "locale": "ja", "fields": { "region": "jp" } }))
        .await
        .assert_invalid(&["fields.region"]);
    app.put(format!("/admin/globals/{}", global.id))
        .acting_as(&admin)
        .json(json!({ "locale": "en", "fields": {} }))
        .await
        .assert_invalid(&["locale"]);
    app.put(format!("/admin/globals/{}", global.id))
        .acting_as(&admin)
        .json(json!({ "locale": "ja", "fields": { "hours": "平日 **9時〜17時**" } }))
        .await
        .assert_redirect_to(format!("/admin/globals/{}/edit?locale=ja", global.id));

    // The form's language is its own prop: the shared `locale` stays the interface language.
    app.get(format!("/admin/globals/{}/edit?locale=ja", global.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("language", json!("ja"))
        .equals("locale", json!("en"));

    // They follow the visitor's interface language, as the rest of the site's chrome does.
    app.get("/")
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .satisfies("modules.pages.globals", |globals: serde_json::Value| {
            let company = &globals["company"];
            company["hours"].as_str().is_some_and(|html| html.contains("9時〜17時"))
                && company["phone"] == "+31 20 123 4567"
                && company["region"] == "Europe"
        });
    app.get("/")
        .await
        .assert_inertia()
        .satisfies("modules.pages.globals", |globals: serde_json::Value| {
            globals["company"]["hours"]
                .as_str()
                .is_some_and(|html| html.contains("9 to 5"))
        });

    Ok(())
}

/// TYPE-15: defining globals takes `content_model.manage` and filling them in `globals.edit`; a
/// global's key never changes, and each site has its own.
#[cfg(module = "admin")]
#[laravel::test]
async fn type_15_globals_belong_to_their_site_and_permissions(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let editor = staff_with(&["admin.access", "globals.edit"]).await?;
    let writer = staff_with(&["admin.access", "pages.view"]).await?;

    app.post("/admin/content-model/globals")
        .acting_as(&editor)
        .json(company())
        .await
        .assert_forbidden();
    let global = defined(&app, &admin).await?;
    app.get("/admin/globals").acting_as(&writer).await.assert_forbidden();
    app.get(format!("/admin/globals/{}/edit", global.id))
        .acting_as(&editor)
        .await
        .assert_ok();

    let mut renamed = company();
    renamed["key"] = json!("firm");
    app.put(format!("/admin/content-model/globals/{}", global.id))
        .acting_as(&admin)
        .json(renamed)
        .await
        .assert_invalid(&["key"]);
    app.post("/admin/content-model/globals")
        .acting_as(&admin)
        .json(company())
        .await
        .assert_invalid(&["key"]);
    let mut nested = company();
    nested["fields"][3]["fields"][0] =
        json!({ "key": "inner", "label": "Inner", "kind": "group", "max": 2, "fields": [] });
    app.put(format!("/admin/content-model/globals/{}", global.id))
        .acting_as(&admin)
        .json(nested)
        .await
        .assert_invalid(&["fields.3.fields.0.kind"]);

    // Another site neither sees nor serves it, and may define its own.
    let shop = create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    app.get(format!("/admin/globals/{}/edit", global.id))
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .await
        .assert_not_found();
    app.get("/")
        .header("host", "shop.test")
        .await
        .assert_inertia()
        .equals("modules.pages.globals", json!({}));
    app.post("/admin/content-model/globals")
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(company())
        .await
        .assert_redirect_to("/admin/content-model");

    app.delete(format!("/admin/content-model/globals/{}", global.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/content-model");
    app.get("/")
        .await
        .assert_inertia()
        .satisfies("modules.pages.globals", |globals: serde_json::Value| globals.get("company").is_none());

    Ok(())
}

/// TYPE-15: assistants read, fill in and define globals with the same checks and permissions.
#[laravel::test]
async fn type_15_ai_tools_reach_globals(_app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let config = laravel::config();
    let call = |user: &User, name: &'static str, args: serde_json::Value| {
        let (user, config) = (user.clone(), config.clone());
        async move { app::tools::call(&user, &config, true, name, args).await }
    };

    assert_eq!(
        call(&admin, "globals_define", company()).await.unwrap()["result"],
        "added"
    );
    let refused = call(
        &admin,
        "globals_update",
        json!({ "key": "company", "fields": { "phone": "" } }),
    )
    .await
    .unwrap_err();
    assert!(refused.contains("phone"), "{refused}");
    call(
        &admin,
        "globals_update",
        json!({ "key": "company", "fields": { "phone": "+81 3 1234 5678" } }),
    )
    .await
    .unwrap();
    call(
        &admin,
        "globals_update",
        json!({ "key": "company", "locale": "ja", "fields": { "hours": "平日" } }),
    )
    .await
    .unwrap();

    let listed = call(&admin, "globals_list", json!({})).await.unwrap();
    let stored = &listed["globals"][0];
    assert_eq!(stored["values"]["phone"], "+81 3 1234 5678");
    assert_eq!(stored["translations"]["ja"]["hours"], "平日");

    let editor = staff_with(&["admin.access", "globals.edit"]).await?;
    assert!(call(&editor, "globals_define", company()).await.is_err());
    assert!(
        call(
            &editor,
            "globals_update",
            json!({ "key": "company", "fields": { "phone": "1" } })
        )
        .await
        .is_ok()
    );
    assert_eq!(
        call(&admin, "globals_remove", json!({ "key": "company" }))
            .await
            .unwrap()["result"],
        "removed"
    );

    Ok(())
}
