//! Plugins installed from Admin → Plugins: signed packages, what they add while switched on for a
//! site, and the checks that keep a package from doing anything else.

use std::collections::BTreeMap;

use app::models::{Page, Permission, Site, User};
use app::modules::plugins::models::Plugin;
use app::modules::plugins::package;
use app::testing::{staff_with, with_module};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;

/// A fixed test key (32 bytes of 7), so the app below trusts it.
const SECRET: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";

fn trusting() -> Application {
    app::testing::configure()
        .with_env("PLUGINS_TRUSTED_KEYS", package::public_key(SECRET).unwrap())
        // The security policy is only sent outside debug mode.
        .with_env("APP_DEBUG", "false")
        .create()
}

fn manifest() -> serde_json::Value {
    json!({
        "id": "notice",
        "name": "Notice",
        "version": "1.0.0",
        "cms": ">=1.5, <2",
        "description": "A coloured notice for pages.",
        "author": "Example Plugins",
        "permissions": [{ "key": "notice.edit", "label": "Edit notices" }],
        "settings": [
            { "key": "colour", "label": "Colour", "kind": "choice", "options": [
                { "value": "blue", "label": "Blue" }, { "value": "red", "label": "Red" }
            ] },
            { "key": "signature", "label": "Signed by", "kind": "text", "max": 40, "default": "The team" }
        ],
        "blocks": [{ "kind": "notice", "label": "Notice", "example": "title: Closed today\ntext: Back tomorrow" }],
        "nav": [{ "label": "Notice help", "url": "https://help.example.com/notice", "permission": "notice.edit", "under": "settings" }],
        "csp": { "img": ["https://img.example.com"] }
    })
}

const TEMPLATE: &str = r#"<div class="cms-block" data-colour="{{ settings.colour }}"><h2>{{ title }}</h2>{{#text}}<p>{{ text }}</p>{{/text}}<p>Signed: {{ settings.signature }}</p></div>"#;

fn files(manifest: &serde_json::Value) -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("plugin.json".to_owned(), manifest.to_string().into_bytes()),
        ("blocks/notice.html".to_owned(), TEMPLATE.as_bytes().to_vec()),
        (
            "lang/ja.json".to_owned(),
            json!({ "Notice help": "お知らせのヘルプ", "Edit notices": "お知らせの編集" })
                .to_string()
                .into_bytes(),
        ),
    ])
}

fn signed(manifest: &serde_json::Value) -> Vec<u8> {
    package::pack(&files(manifest), Some(SECRET)).unwrap()
}

async fn admin() -> laravel::Result<User> {
    User::factory().admin().with_two_factor().create().await
}

async fn install(app: &Application, user: &User, bytes: Vec<u8>) -> laravel::Result<Plugin> {
    app.post("/admin/plugins")
        .acting_as(user)
        .attach("file", Attachment::from_data(bytes, "notice.cmsplugin"))
        .await
        .assert_redirect();
    Ok(Plugin::query().filter(Plugin::key.eq("notice")).first().await?.expect("installed"))
}

#[laravel::test(app = trusting)]
async fn plugins_1_an_installed_plugin_adds_its_block_permission_links_and_origins(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let plugin = install(&app, &admin, signed(&manifest())).await?;
    create!(Page::factory().published() { title: "Hours", slug: "hours", body: "```notice\ntitle: Closed <today>\ntext: Back tomorrow\n```" }).await?;

    // Installed, but off until staff review it and switch it on here.
    app.get(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/plugins/Show")
        .equals("plugin.enabled", false)
        .equals("plugin.permissions.0.key", "notice.edit")
        .equals("plugin.origins.0", "https://img.example.com");
    app.get("/pages/hours")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| html.contains("<code") && !html.contains("<h2>"));
    assert!(Permission::from_key("notice.edit").is_none());

    app.put(format!("/admin/plugins/{}/site", plugin.id))
        .acting_as(&admin)
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect();

    // The block, escaped, with the settings' defaults; the page cache was refreshed.
    app.get("/pages/hours")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(r#"<div class="cms-block"><h2>Closed &lt;today&gt;</h2><p>Back tomorrow</p><p>Signed: The team</p></div>"#)
        });
    app.get("/pages/hours")
        .await
        .assert_header_contains("content-security-policy", "https://img.example.com");

    // Its permission can be granted, and its sidebar link shows to those who hold it.
    app.get("/admin/roles/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("permissions", |options: Vec<serde_json::Value>| {
            options.iter().any(|option| option["key"] == "notice.edit" && option["label"] == "Edit notices")
        });
    app.get("/admin")
        .acting_as(&admin)
        .header("accept-language", "ja")
        .await
        .assert_inertia()
        .equals("modules.plugins.links.0.label", "お知らせのヘルプ")
        .equals("modules.plugins.links.0.under", "settings");
    let editor = staff_with(&["admin.access", "notice.edit"]).await?;
    assert!(editor.can_do(Permission::Module("notice.edit")).await?);

    Ok(())
}

#[laravel::test(app = trusting)]
async fn plugins_2_settings_are_checked_and_reach_the_block(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let plugin = install(&app, &admin, signed(&manifest())).await?;
    create!(Page::factory().published() { title: "Hours", slug: "hours", body: "```notice\ntitle: Hi\n```" }).await?;

    app.put(format!("/admin/plugins/{}/settings", plugin.id))
        .acting_as(&admin)
        .json(json!({ "values": { "colour": "green", "signature": "x".repeat(41) } }))
        .await
        .assert_invalid(&["values.colour", "values.signature"]);
    app.put(format!("/admin/plugins/{}/settings", plugin.id))
        .acting_as(&admin)
        .json(json!({ "values": { "colour": "red", "signature": "Ana" } }))
        .await
        .assert_redirect();
    app.get(format!("/admin/plugins/{}/settings", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("values.colour", "red");
    app.put(format!("/admin/plugins/{}/site", plugin.id))
        .acting_as(&admin)
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect();
    app.get("/pages/hours")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| html.contains("Signed: Ana"));

    // An update that asks for more (a new origin) is switched off again until reviewed.
    let mut more = manifest();
    more["version"] = json!("1.1.0");
    more["csp"]["frame"] = json!(["https://video.example.com"]);
    install(&app, &admin, signed(&more)).await?;
    app.get("/pages/hours")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| !html.contains("Signed: Ana"));

    // Removed: gone from every site, with its settings.
    app.delete(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/plugins");
    assert!(Plugin::find(plugin.id).await?.is_none());

    Ok(())
}

#[laravel::test(app = trusting)]
async fn plugins_3_packages_that_arent_trusted_or_well_formed_are_refused(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let upload = |bytes: Vec<u8>| {
        app.post("/admin/plugins")
            .acting_as(&admin)
            .attach("file", Attachment::from_data(bytes, "bad.cmsplugin"))
    };

    // Unsigned, signed by another key, or changed after signing.
    upload(package::pack(&files(&manifest()), None).unwrap()).await.assert_invalid(&["file"]);
    let (other, _) = package::keygen().unwrap();
    upload(package::pack(&files(&manifest()), Some(&other)).unwrap()).await.assert_invalid(&["file"]);
    let mut tampered = files(&manifest());
    let signature = {
        let packed = package::pack(&tampered, Some(SECRET)).unwrap();
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(packed)).unwrap();
        let mut file = archive.by_name("signature.json").unwrap();
        let mut contents = Vec::new();
        std::io::Read::read_to_end(&mut file, &mut contents).unwrap();
        contents
    };
    tampered.insert("blocks/notice.html".into(), b"<script>alert(1)</script>".to_vec());
    let mut repacked = package::pack(&tampered, None).unwrap();
    {
        let mut archive = zip::ZipWriter::new_append(std::io::Cursor::new(&mut repacked)).unwrap();
        archive.start_file("signature.json", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut archive, &signature).unwrap();
        archive.finish().unwrap();
    }
    upload(repacked).await.assert_invalid(&["file"]);

    // Well signed, but asking for what plugins can't have.
    let mut bad = Vec::new();
    for (path, value) in [
        ("id", json!("pages")),
        ("cms", json!(">=9")),
        ("permissions", json!([{ "key": "pages.publish", "label": "Publish" }])),
        ("nav", json!([{ "label": "Evil", "url": "javascript:alert(1)" }])),
        ("csp", json!({ "img": ["http://insecure.example.com"] })),
        ("blocks", json!([{ "kind": "hero", "label": "Hero" }])),
        ("extra", json!(true)),
    ] {
        let mut manifest = manifest();
        manifest[path] = value;
        bad.push(manifest);
    }
    for manifest in bad {
        upload(signed(&manifest)).await.assert_invalid(&["file"]);
    }
    let mut code = files(&manifest());
    code.insert("blocks/notice.html".into(), b"{{{ raw }}}".to_vec());
    upload(package::pack(&code, Some(SECRET)).unwrap()).await.assert_invalid(&["file"]);
    let mut script = files(&manifest());
    script.insert("plugin.wasm".into(), b"\0asm".to_vec());
    upload(package::pack(&script, Some(SECRET)).unwrap()).await.assert_invalid(&["file"]);

    assert_eq!(Plugin::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = trusting)]
async fn plugins_4_installing_and_switching_need_their_permissions(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let plugin = install(&app, &admin, signed(&manifest())).await?;
    let manager = staff_with(&["admin.access", "plugins.manage"]).await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin/plugins")
        .acting_as(&manager)
        .await
        .assert_inertia()
        .component("admin/plugins/Index")
        .equals("canInstall", false)
        .equals("installed.0.key", "notice");
    app.post("/admin/plugins")
        .acting_as(&manager)
        .attach("file", Attachment::from_data(signed(&manifest()), "notice.cmsplugin"))
        .await
        .assert_forbidden();
    app.delete(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&manager)
        .await
        .assert_forbidden();
    app.put(format!("/admin/plugins/{}/site", plugin.id))
        .acting_as(&manager)
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect();

    app.get("/admin/plugins").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/plugins").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test(app = trusting)]
async fn plugins_5_a_plugin_is_switched_on_per_site(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let plugin = install(&app, &admin, signed(&manifest())).await?;
    let shop = create!(Site {
        key: "shop",
        name: "Shop",
        hosts: r#"["shop.test"]"#
    })
    .await?;
    app.put(format!("/admin/plugins/{}/site", plugin.id))
        .acting_as(&admin)
        .with_session(json!({ "admin_site": shop.id }))
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect();

    app.get("/")
        .header("host", "shop.test")
        .await
        .assert_header_contains("content-security-policy", "https://img.example.com");
    let main = app.get("/").await;
    let policy = main.header("content-security-policy").unwrap_or_default();
    assert!(!policy.contains("https://img.example.com"));

    Ok(())
}

#[laravel::test(app = trusting)]
async fn plugins_6_ai_tools_list_switch_and_configure(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    install(&app, &admin, signed(&manifest())).await?;
    let config = laravel::config();
    let call = |name: &'static str, args: serde_json::Value| app::tools::call(&admin, &config, true, name, args);

    let listed = call("plugins_list", json!({})).await.unwrap();
    assert_eq!(listed["plugins"][0]["key"], "notice");
    assert_eq!(listed["plugins"][0]["settingValues"]["signature"], "The team");

    call("plugins_configure", json!({ "key": "notice", "values": { "colour": "blue", "signature": "Bo" } }))
        .await
        .unwrap();
    assert!(call("plugins_configure", json!({ "key": "notice", "values": { "colour": "pink" } })).await.is_err());
    call("plugins_switch", json!({ "key": "notice", "enabled": true })).await.unwrap();
    let listed = call("plugins_list", json!({})).await.unwrap();
    assert_eq!(listed["plugins"][0]["enabled"], true);
    assert_eq!(listed["plugins"][0]["settingValues"]["signature"], "Bo");
    assert!(call("plugins_switch", json!({ "key": "missing", "enabled": true })).await.is_err());

    Ok(())
}

#[laravel::test(app = plugins_off)]
async fn plugins_7_the_module_can_be_switched_off(app: Application) {
    app.get("/admin/plugins").await.assert_not_found();
}

fn plugins_off() -> Application {
    with_module("plugins", false).create()
}

fn unsigned_allowed() -> Application {
    app::testing::configure().with_env("PLUGINS_ALLOW_UNSIGNED", "true").create()
}

/// The example in modules/plugins/examples/ packs and installs, so it stays a working one to copy.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_8_the_example_plugin_packs_installs_and_renders(app: Application) -> laravel::Result<()> {
    // Forward slashes: the command line reads a backslash as an escape.
    let folder = format!("{}/modules/plugins/examples/opening-notice", app::ROOT).replace('\\', "/");
    let output = std::env::temp_dir().join(format!("opening-notice-{}.cmsplugin", std::process::id()));
    let output_arg = output.display().to_string().replace('\\', "/");
    app.command(&format!("plugins:pack {folder} --output={output_arg}"))
        .await
        .assert_successful()
        .assert_error_output_contains("unsigned");
    let bytes = std::fs::read(&output)?;
    let _ = std::fs::remove_file(&output);

    let admin = admin().await?;
    app.post("/admin/plugins")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(bytes, "opening-notice.cmsplugin"))
        .await
        .assert_redirect();
    let plugin = Plugin::query()
        .filter(Plugin::key.eq("opening-notice"))
        .first()
        .await?
        .expect("installed");
    app.put(format!("/admin/plugins/{}/site", plugin.id))
        .acting_as(&admin)
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect();
    create!(Page::factory().published() { title: "Hours", slug: "hours", body: "```opening-notice\ntitle: Closed on Monday\nlink: /contact\n```" }).await?;

    app.get("/pages/hours")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(r#"<h2 class="cms-block-title">Closed on Monday</h2>"#)
                && html.contains(r#"<a class="cms-button" href="/contact" rel="noopener noreferrer nofollow">Contact us</a>"#)
                && html.contains("The team")
        });

    Ok(())
}
