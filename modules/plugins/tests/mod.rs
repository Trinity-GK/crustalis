//! Plugins installed from Admin → Plugins: signed packages, what they add while switched on for a
//! site, and the checks that keep a package from doing anything else.

use std::collections::BTreeMap;

use app::models::{Permission, Site, User};
use cms_module_pages::models::Page;
use app::modules::plugins::models::Plugin;
use app::modules::plugins::events::PluginEvent;
use app::modules::plugins::package;
use app::testing::{staff_with, with_module};
use laravel::http::client::Attachment;
use laravel::model::create;
use app::testing::sudo;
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

    // Its permission can be granted (in the accounts module's roles editor), and its sidebar link
    // shows to those who hold it.
    #[cfg(module = "accounts")]
    app.get("/admin/roles/create")
        .acting_as(&admin)
        .with_session(sudo())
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
        .equals("values.colour", "red")
        .equals("plugin.enabled", false);
    app.put(format!("/admin/plugins/{}/site", plugin.id))
        .acting_as(&admin)
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect();
    app.get(format!("/admin/plugins/{}/settings", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("plugin.enabled", true);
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

/// Builds a plugin crate in this repository to WebAssembly and returns the file it made. Needs the
/// target: `rustup target add wasm32-unknown-unknown`.
fn build_plugin(folder: &str, name: &str) -> std::path::PathBuf {
    let target = format!("{}/target/plugin-examples", app::ROOT);
    let status = std::process::Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(["build", "--release", "--quiet", "--target", "wasm32-unknown-unknown", "--target-dir", &target])
        .current_dir(format!("{}/{folder}", app::ROOT))
        .env_remove("CARGO_TARGET_DIR")
        .env(
            "CARGO_BUILD_BUILD_DIR",
            std::env::var("CARGO_BUILD_BUILD_DIR").unwrap_or_else(|_| format!("{target}/build")),
        )
        .status()
        .expect("cargo runs");
    assert!(
        status.success(),
        "{folder} didn't build; is the target installed (rustup target add wasm32-unknown-unknown)?"
    );
    std::path::PathBuf::from(format!("{target}/wasm32-unknown-unknown/release/{name}.wasm"))
}

async fn install_unsigned(app: &Application, user: &User, bytes: Vec<u8>, key: &str) -> laravel::Result<Plugin> {
    app.post("/admin/plugins")
        .acting_as(user)
        .attach("file", Attachment::from_data(bytes, "plugin.cmsplugin"))
        .await
        .assert_redirect();
    Ok(Plugin::query().filter(Plugin::key.eq(key)).first().await?.expect("installed"))
}

async fn switch_on(app: &Application, user: &User, plugin: &Plugin) {
    app.put(format!("/admin/plugins/{}/site", plugin.id))
        .acting_as(user)
        .json(json!({ "enabled": true }))
        .await
        .assert_redirect();
}

/// The countdown example, built and packed by `plugins:pack --code`.
async fn countdown_package(app: &Application, name: &str) -> laravel::Result<Vec<u8>> {
    example_package(app, "countdown", "countdown", name).await
}

/// Builds and packs one of the examples in modules/plugins/examples.
async fn example_package(app: &Application, example: &str, crate_name: &str, name: &str) -> laravel::Result<Vec<u8>> {
    let wasm = build_plugin(&format!("modules/plugins/examples/{example}"), crate_name);
    let folder = format!("{}/modules/plugins/examples/{example}", app::ROOT).replace('\\', "/");
    let output = std::env::temp_dir().join(format!("{example}-{}-{name}.cmsplugin", std::process::id()));
    let output_arg = output.display().to_string().replace('\\', "/");
    let code_arg = wasm.display().to_string().replace('\\', "/");
    app.command(&format!("plugins:pack {folder} --output={output_arg} --code={code_arg}"))
        .await
        .assert_successful();
    let bytes = std::fs::read(&output)?;
    let _ = std::fs::remove_file(&output);
    Ok(bytes)
}

/// The example with code packs, installs and runs everywhere it hooks in.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_9_the_code_example_runs_its_block_check_route_tool_and_schedule(app: Application) -> laravel::Result<()> {
    let bytes = countdown_package(&app, "9").await?;
    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, bytes, "countdown").await?;
    app.get(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("plugin.code.capabilities", json!(["records", "content", "write", "mail"]))
        .equals("plugin.code.events", json!(["page.went_live"]))
        .equals("plugin.code.routes", "/plugins/countdown/")
        .equals("plugin.code.schedule", json!(["daily"]))
        .equals("plugin.code.tools.0.key", "days_until");
    switch_on(&app, &admin, &plugin).await;

    create!(Page::factory().published() {
        title: "Launch",
        slug: "launch",
        body: "```countdown\ntitle: The launch\ndate: 2999-01-01\n```\n\n```countdown\ntitle: Last year\ndate: 2000-01-01\n```",
    })
    .await?;
    app.get("/pages/launch")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains(r#"<h2 class="cms-block-title">The launch</h2>"#)
                && html.contains(" days to go</p>")
                && html.contains("It's here!</p>")
        });

    let problems = cms_module_pages::support::content_checks::run(cms_module_pages::support::content_checks::Draft {
        title: "Sale".into(),
        body: "```countdown\ntitle: Soon\n```\n\n```countdown\ndate: 2000-01-01\n```".into(),
        ..Default::default()
    })
    .await?;
    let rules: Vec<&str> = problems.iter().map(|problem| problem.rule.as_str()).collect();
    assert!(rules.contains(&"countdown.no-date"), "{rules:?}");
    assert!(rules.contains(&"countdown.past"), "{rules:?}");

    app.get("/plugins/countdown/days?date=2000-01-01")
        .await
        .assert_ok()
        .assert_header("content-type", "application/json; charset=utf-8")
        .assert_json_path("date", "2000-01-01");
    app.get("/plugins/countdown/days?date=soon").await.assert_status(422);

    let config = laravel::config();
    let answer = app::tools::call(
        &admin,
        &config,
        true,
        "plugins_call",
        json!({ "key": "countdown", "tool": "days_until", "arguments": { "date": "2999-01-01" } }),
    )
    .await
    .unwrap();
    assert!(answer["days"].as_i64().unwrap() > 300_000);

    // Page events are queued for the plugins that hear them, and run on the page's site.
    let queue = laravel::queue::fake();
    let launch = Page::on_site().filter(Page::slug.eq("launch")).first().await?.unwrap();
    cms_module_pages::events::PageWentLive { page: launch.clone() }.dispatch().await?;
    create!(Page::factory() { title: "Draft", slug: "draft" }).await?;
    queue.assert_pushed_times::<PluginEvent>(1);
    let pushed = queue.pushed::<PluginEvent>();
    let event = pushed[0].job();
    assert_eq!(event.event, "page.went_live");
    assert!(event.data.contains(r#""slug":"launch""#), "{}", event.data);
    app.job(PluginEvent {
        plugin: event.plugin.clone(),
        site: event.site,
        event: event.event.clone(),
        data: event.data.clone(),
    })
    .await
    .assert_succeeded();
    drop(queue);
    app.get("/admin/plugins/countdown/screens")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("screen.sections.0.items.0.value", "1");

    app.command("plugins:schedule daily").await.assert_successful();
    let records = app::modules::plugins::models::PluginRecord::query()
        .filter(app::modules::plugins::models::PluginRecord::plugin_id.eq(plugin.id))
        .count()
        .await?;
    assert_eq!(records, 2);

    // Removing it takes its code and data with it.
    app.delete(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(app::modules::plugins::models::PluginRecord::query().count().await?, 0);
    assert_eq!(app::modules::plugins::models::PluginCode::query().count().await?, 0);
    app.get("/plugins/countdown/days?date=2000-01-01").await.assert_not_found();

    Ok(())
}

fn greedy_manifest(capabilities: &[&str]) -> serde_json::Value {
    json!({
        "id": "greedy",
        "name": "Greedy",
        "version": "1.0.0",
        "cms": ">=1.5, <2",
        "blocks": [{ "kind": "greedy", "label": "Greedy" }],
        "code": {
            "capabilities": capabilities,
            "hosts": if capabilities.contains(&"http") { json!(["api.example.com"]) } else { json!([]) },
            "routes": true,
            "section": true
        }
    })
}

fn greedy_package(manifest: &serde_json::Value) -> Vec<u8> {
    let wasm = std::fs::read(build_plugin("modules/plugins/tests/greedy", "greedy")).unwrap();
    let files = BTreeMap::from([
        ("plugin.json".to_owned(), manifest.to_string().into_bytes()),
        ("plugin.wasm".to_owned(), package::componentize(wasm).unwrap()),
    ]);
    package::pack(&files, None).unwrap()
}

/// A plugin that loops, hoards memory, reaches past its capabilities or answers with HTML is
/// stopped, and the page around it still renders.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_10_plugin_code_stays_inside_its_limits(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, greedy_package(&greedy_manifest(&["http"])), "greedy").await?;
    app.get("/plugins/greedy/").await.assert_not_found();
    switch_on(&app, &admin, &plugin).await;

    create!(Page::factory().published() {
        title: "Greedy",
        slug: "greedy",
        body: "Before.\n\n```greedy\nforever\n```\n\n```greedy\nhello\n```\n\nAfter.",
    })
    .await?;
    app.get("/pages/greedy")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| {
            html.contains("Before.") && html.contains("<p>Fine: hello</p>") && html.contains("After.") && !html.contains("<script")
        })
        .equals("sections.plugins.sections.0.key", "greedy")
        .satisfies("sections.plugins.sections.0.html", |html: String| {
            html.contains("<p>Under Greedy</p>") && !html.contains("<script") && !html.contains("onerror")
        });

    app.get("/plugins/greedy/memory").await.assert_status(503);
    app.get("/plugins/greedy/records")
        .await
        .assert_status(403)
        .assert_see("records capability");
    // Nor can it ask whether someone has an account.
    app.get("/plugins/greedy/about/999999")
        .await
        .assert_status(403)
        .assert_see("records capability");
    app.get("/plugins/greedy/fetch")
        .await
        .assert_status(403)
        .assert_see("isn't a host the plugin may reach");
    app.get("/plugins/greedy/write")
        .await
        .assert_status(403)
        .assert_see("write capability");
    app.get("/plugins/greedy/html").await.assert_status(502);
    app.get("/plugins/greedy/headers")
        .header("cookie", "secret=1")
        .header("authorization", "Bearer secret")
        .await
        .assert_ok()
        .assert_dont_see("secret");

    // An update must be newer than what's installed...
    let mut update = greedy_manifest(&["http", "records", "write"]);
    app.post("/admin/plugins")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(greedy_package(&update), "greedy.cmsplugin"))
        .await
        .assert_invalid(&["file"]);
    // ...and one asking for more is off until someone switches it on again.
    update["version"] = json!("1.1.0");
    app.post("/admin/plugins")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(greedy_package(&update), "greedy.cmsplugin"))
        .await
        .assert_redirect();
    app.get("/plugins/greedy/").await.assert_not_found();

    // With `records`, it keeps notes only about people who have an account.
    switch_on(&app, &admin, &plugin).await;
    app.get("/plugins/greedy/about/0").await.assert_status(403).assert_see("no user 0");
    app.get("/plugins/greedy/about/999999").await.assert_status(403).assert_see("no user 999999");
    app.get(format!("/plugins/greedy/about/{}", admin.id)).await.assert_ok();
    let note = app::modules::plugins::models::PluginRecord::query().first().await?.unwrap();
    assert_eq!(note.user_id, admin.id);

    // What visitors send can be kept, so how much it keeps on a site is capped.
    use app::modules::plugins::runtime::MOST_RECORDS;
    for chunk in 0..MOST_RECORDS / 1000 {
        let rows: Vec<_> = (0..1000)
            .map(|index| {
                laravel::db::values! {
                    plugin_id: note.plugin_id,
                    site_id: note.site_id,
                    user_id: 0,
                    collection: "filler",
                    key: format!("{chunk}-{index}"),
                    value: "",
                }
            })
            .collect();
        laravel::db::table("plugin_records").insert(rows).await?;
    }
    app.get("/plugins/greedy/records")
        .await
        .assert_status(403)
        .assert_see("the most records it may");

    // With `write`, it still can't write on its own: only while someone acts through it.
    app.get("/plugins/greedy/write")
        .await
        .assert_status(403)
        .assert_see("only write while someone uses it");
    assert!(Page::query().filter(Page::slug.eq("taken-over")).first().await?.is_none());

    Ok(())
}

/// Code and its description come together, and the code must be a component of the interface.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_11_code_is_checked_before_its_installed(app: Application) -> laravel::Result<()> {
    let wasm = package::componentize(std::fs::read(build_plugin("modules/plugins/tests/greedy", "greedy"))?).unwrap();
    let refused = |manifest: serde_json::Value, wasm: Option<Vec<u8>>| {
        let mut files = BTreeMap::from([("plugin.json".to_owned(), manifest.to_string().into_bytes())]);
        if let Some(wasm) = wasm {
            files.insert("plugin.wasm".to_owned(), wasm);
        }
        package::read(&package::pack(&files, None).unwrap(), &[], true).unwrap_err()
    };

    let mut no_code = greedy_manifest(&[]);
    no_code.as_object_mut().unwrap().remove("code");
    assert!(refused(no_code, Some(wasm.clone())).contains("no \"code\""));
    assert!(refused(greedy_manifest(&[]), None).contains("no plugin.wasm"));
    let garbage = refused(greedy_manifest(&[]), Some(b"\0asm\x0d\0\x01\0nonsense".to_vec()));
    assert!(garbage.contains("isn't a WebAssembly component"), "{garbage}");
    assert!(refused(greedy_manifest(&["files"]), Some(wasm.clone())).contains("isn't a capability"));
    // Email needs its recipients declared, and any address needs mail-anyone as well.
    assert!(refused(greedy_manifest(&["mail"]), Some(wasm.clone())).contains("recipients it may email"));
    let mut anyone = greedy_manifest(&["mail"]);
    anyone["code"]["mail"] = json!({ "to": ["staff", "address"] });
    assert!(refused(anyone, Some(wasm.clone())).contains("mail-anyone"));
    let mut unknown = greedy_manifest(&["mail"]);
    unknown["code"]["mail"] = json!({ "to": ["everyone"] });
    assert!(refused(unknown, Some(wasm.clone())).contains("isn't a kind of recipient"));

    let mut private_host = greedy_manifest(&["http"]);
    private_host["code"]["hosts"] = json!(["db.internal"]);
    assert!(refused(private_host, Some(wasm.clone())).contains("public host"));
    let mut no_hosts = greedy_manifest(&["http"]);
    no_hosts["code"]["hosts"] = json!([]);
    assert!(refused(no_hosts, Some(wasm.clone())).contains("needs the hosts"));
    let mut bad_tool = greedy_manifest(&[]);
    bad_tool["code"]["tools"] = json!([{ "name": "Run!", "description": "x" }]);
    assert!(refused(bad_tool, Some(wasm.clone())).contains("Tool"));
    let mut unknown_event = greedy_manifest(&["content"]);
    unknown_event["code"]["events"] = json!(["user.deleted"]);
    assert!(refused(unknown_event, Some(wasm.clone())).contains("isn't an event"));
    let mut blind_event = greedy_manifest(&[]);
    blind_event["code"]["events"] = json!(["page.created"]);
    assert!(refused(blind_event, Some(wasm)).contains("content capability"));

    let _ = app;
    Ok(())
}

/// The example's screen lists, adds and removes dates, and its card shows the next one.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_12_code_draws_admin_screens_and_an_overview_card(app: Application) -> laravel::Result<()> {
    let bytes = countdown_package(&app, "12").await?;
    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, bytes, "countdown").await?;
    app.get(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("plugin.code.screens.0.key", "/admin/plugins/countdown/screens")
        .equals("plugin.code.dashboard", true)
        .equals("plugin.code.section", true)
        .equals("pageFields.0.label", "Show the next date under this page");

    // Until it's on, its screens don't exist.
    app.get("/admin/plugins/countdown/screens").acting_as(&admin).await.assert_not_found();
    switch_on(&app, &admin, &plugin).await;

    app.get("/admin/plugins/countdown/screens")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/plugins/Screen")
        .equals("screen.title", "Countdowns")
        .equals("screen.sections.1.type", "table")
        .equals("screen.sections.1.empty", "No dates yet.")
        .equals("screen.sections.2.fields.1.kind", "date");
    app.get("/admin").acting_as(&admin).await.assert_inertia().missing("cards.plugins");

    app.post("/admin/plugins/countdown/screens/add")
        .acting_as(&admin)
        .json(json!({ "title": "", "date": "soon" }))
        .await
        .assert_invalid(&["title"]);
    app.post("/admin/plugins/countdown/screens/add")
        .acting_as(&admin)
        .json(json!({ "title": "Launch", "date": "2999-01-01" }))
        .await
        .assert_redirect_to("/admin/plugins/countdown/screens");

    app.get("/admin/plugins/countdown/screens")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("screen.sections.1.rows.0.0", "Launch")
        .equals("screen.sections.3.items.0.action", "/delete/launch")
        .equals("screen.sections.0.items.1.value", "1");

    // Who added the date is a user record: it's in their data export (the accounts module's page)
    // and goes with their account.
    #[cfg(module = "accounts")]
    {
        let export = app
            .get("/settings/account/export")
            .acting_as(&admin)
            .with_session(app::testing::sudo())
            .await;
        let data: serde_json::Value = serde_json::from_str(&export.text())?;
        let added = &data["modules"]["plugins"][0];
        assert_eq!((added["plugin"].as_str(), added["collection"].as_str()), (Some("countdown"), Some("added")));
        assert_eq!((added["key"].as_str(), added["value"].as_str()), (Some("launch"), Some("Launch")));
    }
    app::modules::forget(&admin).await?;
    let records = app::modules::plugins::models::PluginRecord::query().get().await?;
    assert!(records.iter().all(|record| record.user_id == 0), "{records:?}");
    assert!(records.iter().any(|record| record.key == "launch"));
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("cards.plugins.cards.0.key", "countdown")
        .equals("cards.plugins.cards.0.link", "/admin/plugins/countdown/screens")
        .equals("cards.plugins.cards.0.card.sections.0.items.0.label", "Launch");

    // Its page field shows in the page form, and where an editor ticks it, the section shows the
    // next date under the page.
    let about = create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    app.get("/pages/about").await.assert_inertia().missing("sections.plugins");
    app.get(format!("/admin/pages/{}/edit", about.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("fieldSections", |sections: Vec<serde_json::Value>| {
            sections.iter().any(|section| {
                section["module"] == "countdown"
                    && section["title"] == "Countdown"
                    && section["fields"][0]["label"] == "Show the next date under this page"
            })
        })
        .equals("fieldValues.countdown.next_date", false);
    let save = |next_date: serde_json::Value| {
        app.put(format!("/admin/pages/{}", about.id)).acting_as(&admin).json(json!({
            "title": about.title,
            "slug": about.slug,
            "body": about.body,
            "status": "published",
            "fields": { "countdown": { "next_date": next_date } },
        }))
    };
    save(json!("soon")).await.assert_invalid(&["fields.countdown.next_date"]);
    save(json!(true)).await.assert_redirect();
    app.get("/pages/about")
        .await
        .assert_inertia()
        .equals("fields.countdown.next_date", true)
        .satisfies("sections.plugins.sections.0.html", |html: String| {
            html.starts_with("<p>Coming up: <strong>Launch</strong>, in ") && html.ends_with(" days.</p>")
        });
    create!(Page::factory().published() { title: "News", slug: "news", content_type: "post" }).await?;
    app.get("/blog/news").await.assert_inertia().missing("sections.plugins");

    let member = staff_with(&[]).await?;
    app.get("/admin/plugins/countdown/screens").acting_as(&member).await.assert_forbidden();
    app.get("/admin/plugins/elsewhere/screens").acting_as(&admin).await.assert_not_found();
    // Only plain paths reach a screen, so `..` or an encoded slash can't step past its permission.
    for odd in ["/admin/plugins/countdown/screens/add/../delete", "/admin/plugins/countdown/screens/add%2F..%2Fdelete"] {
        app.get(odd).acting_as(&admin).await.assert_not_found();
    }

    app.post("/admin/plugins/countdown/screens/delete/launch")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/plugins/countdown/screens");
    app.get("/admin").acting_as(&admin).await.assert_inertia().missing("cards.plugins");
    Ok(())
}

/// The example drafts a page for a date as whoever presses its button, by their role's rules: a
/// draft first, the same page again later, and once it's live, changes that wait for approval.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_13_code_writes_drafts_through_the_editing_rules(app: Application) -> laravel::Result<()> {
    use app::models::AuditLog;
use cms_module_pages::models::{PageChange, PageStatus};

    let bytes = countdown_package(&app, "13").await?;
    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, bytes, "countdown").await?;
    app.get(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("plugin.code.capabilities", json!(["records", "content", "write", "mail"]));
    switch_on(&app, &admin, &plugin).await;
    app.post("/admin/plugins/countdown/screens/add")
        .acting_as(&admin)
        .json(json!({ "title": "Launch", "date": "2999-01-01" }))
        .await
        .assert_redirect_to("/admin/plugins/countdown/screens");
    app.get("/admin/plugins/countdown/screens")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("screen.sections.3.items.1.action", "/page/launch");

    // Someone whose role can't create pages can't have the plugin do it for them.
    let viewer = staff_with(&["admin.access", "pages.view"]).await?;
    app.post("/admin/plugins/countdown/screens/page/launch")
        .acting_as(&viewer)
        .await
        .assert_invalid(&["title"]);
    assert!(!Page::query().filter(Page::slug.eq("countdown-launch")).exists().await?);

    // A writer gets a draft, by them, that they can't publish.
    let writer = staff_with(&["admin.access", "pages.view", "pages.create", "pages.edit"]).await?;
    app.post("/admin/plugins/countdown/screens/page/launch")
        .acting_as(&writer)
        .await
        .assert_redirect_to("/admin/plugins/countdown/screens");
    let page = Page::query().filter(Page::slug.eq("countdown-launch")).first().await?.expect("drafted");
    assert_eq!((page.status, page.author_id), (PageStatus::Draft, Some(writer.id)));
    assert_eq!(page.title, "Countdown: Launch");
    assert!(page.body.contains("date: 2999-01-01"), "{}", page.body);
    let audit = AuditLog::query().filter(AuditLog::event.eq("plugin.wrote")).get().await?;
    assert_eq!(audit.len(), 1);
    assert!(audit[0].description.contains("countdown"), "{}", audit[0].description);

    // Pressing again saves the same draft.
    app.post("/admin/plugins/countdown/screens/page/launch")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/plugins/countdown/screens");
    assert_eq!(Page::query().get().await?.len(), 1);

    // Once it's live, even a publisher's changes through the plugin wait for approval.
    let mut page = Page::find(page.id).await?.expect("page");
    laravel::model::update!(page { status: PageStatus::Published, published_at: Some(laravel::now().timestamp()) }).await?;
    app.post("/admin/plugins/countdown/screens/add")
        .acting_as(&admin)
        .json(json!({ "title": "Launch", "date": "2999-02-01" }))
        .await
        .assert_redirect();
    app.post("/admin/plugins/countdown/screens/page/launch")
        .acting_as(&admin)
        .await
        .assert_redirect_to("/admin/plugins/countdown/screens");
    let live = Page::find(page.id).await?.expect("page");
    assert!(live.body.contains("date: 2999-01-01"), "the live page changed: {}", live.body);
    let waiting = PageChange::of(&live).await?;
    assert_eq!(waiting.len(), 1);
    assert!(waiting[0].body.contains("date: 2999-02-01"), "{}", waiting[0].body);
    Ok(())
}

/// What `npm run make:plugin` writes builds, packs, installs and works as it is: its block, its
/// screen keeping notes, and its daily run.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_14_the_template_installs_and_runs_as_it_is(app: Application) -> laravel::Result<()> {
    let folder = format!("target/plugin-template-{}", std::process::id());
    let _ = std::fs::remove_dir_all(format!("{}/{folder}", app::ROOT));
    let made = std::process::Command::new("node")
        .args(["scripts/make-plugin.mjs", "tmpl-check", &format!("--dir={folder}")])
        .current_dir(app::ROOT)
        .status()
        .expect("node runs");
    assert!(made.success());

    let wasm = build_plugin(&folder, "tmpl_check");
    let output = std::env::temp_dir().join(format!("tmpl-check-{}.cmsplugin", std::process::id()));
    let output_arg = output.display().to_string().replace('\\', "/");
    let code_arg = wasm.display().to_string().replace('\\', "/");
    let root = app::ROOT.replace('\\', "/");
    app.command(&format!("plugins:pack {root}/{folder} --output={output_arg} --code={code_arg}"))
        .await
        .assert_successful();
    let bytes = std::fs::read(&output)?;
    let _ = std::fs::remove_file(&output);
    let _ = std::fs::remove_dir_all(format!("{}/{folder}", app::ROOT));

    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, bytes, "tmpl-check").await?;
    switch_on(&app, &admin, &plugin).await;

    create!(Page::factory().published() {
        title: "Hello",
        slug: "hello",
        body: "```tmpl-check\nNice to see you.\n```",
    })
    .await?;
    app.get("/pages/hello").await.assert_inertia().satisfies("bodyHtml", |html: String| {
        html.contains("Hello from Tmpl check") && html.contains("Nice to see you.")
    });

    app.get("/admin/plugins/tmpl-check/screens")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("screen.title", "Tmpl check")
        .equals("screen.sections.0.items.0.value", "Not yet");
    app.post("/admin/plugins/tmpl-check/screens/notes")
        .acting_as(&admin)
        .json(json!({ "text": "" }))
        .await
        .assert_invalid(&["text"]);
    app.post("/admin/plugins/tmpl-check/screens/notes")
        .acting_as(&admin)
        .json(json!({ "text": "Order more boxes" }))
        .await
        .assert_redirect_to("/admin/plugins/tmpl-check/screens");

    app.command("plugins:schedule daily").await.assert_successful();
    app.get("/admin/plugins/tmpl-check/screens")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("screen.sections.1.rows.0.0", "Order more boxes")
        .satisfies("screen.sections.0.items.0.value", |value: String| value != "Not yet");
    Ok(())
}

/// Events about people reach a plugin with the `people` capability, naming each person by a token
/// of the plugin's own and never by their address; without the capability it isn't installed.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_15_events_about_people_carry_person_tokens(app: Application) -> laravel::Result<()> {
    use app::events::Person;
    use app::modules::plugins::people;

    let admin = admin().await?;
    let mut blind = greedy_manifest(&["content"]);
    blind["code"]["events"] = json!(["contact.received"]);
    app.post("/admin/plugins")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(greedy_package(&blind), "plugin.cmsplugin"))
        .await
        .assert_redirect();
    assert_eq!(Plugin::query().count().await?, 0);

    let mut manifest = greedy_manifest(&["people"]);
    manifest["code"]["events"] = json!(["contact.received", "user.registered"]);
    let plugin = install_unsigned(&app, &admin, greedy_package(&manifest), "greedy").await?;
    switch_on(&app, &admin, &plugin).await;

    let queue = laravel::queue::fake();
    let issued = laravel::now().timestamp().as_second() - 10;
    app.post("/contact")
        .json(json!({
            "name": "Ada",
            "email": "ada@example.com",
            "message": "Hello, a question about prices.",
            "website": "",
            "form_token": laravel::crypt::encrypt_string(&issued.to_string())?,
        }))
        .await
        .assert_redirect();
    let user = User::factory().create().await?;
    app::events::Registered { user_id: user.id }.dispatch().await?;

    let pushed = queue.pushed::<PluginEvent>();
    let events: Vec<&PluginEvent> = pushed.iter().map(|job| job.job()).collect();
    assert_eq!(events.len(), 2);
    let contact: serde_json::Value = serde_json::from_str(&events[0].data)?;
    assert_eq!((events[0].event.as_str(), contact["name"].as_str()), ("contact.received", Some("Ada")));
    assert!(!events[0].data.contains("ada@example.com"), "{}", events[0].data);
    let token = contact["sender"].as_str().expect("a person token");
    assert_eq!(
        people::person(plugin.id, events[0].site, token).await?,
        Some(Person::Address("ada@example.com".into()))
    );
    // Another plugin, or another site, can't use it.
    assert_eq!(people::person(plugin.id + 1, events[0].site, token).await?, None);
    assert_eq!(people::person(plugin.id, events[0].site + 1, token).await?, None);

    let signed_up: serde_json::Value = serde_json::from_str(&events[1].data)?;
    assert_eq!(events[1].event, "user.registered");
    assert!(!events[1].data.contains(&user.email), "{}", events[1].data);
    let user_token = signed_up["user"].as_str().expect("a person token");
    assert_eq!(people::person(plugin.id, events[1].site, user_token).await?, Some(Person::User(user.id)));

    // The plugin hears it from the queue.
    app.job(PluginEvent {
        plugin: events[0].plugin.clone(),
        site: events[0].site,
        event: events[0].event.clone(),
        data: events[0].data.clone(),
    })
    .await
    .assert_succeeded();
    drop(queue);

    // Deleting the account forgets its tokens; removing the plugin forgets the rest.
    app::modules::forget(&user).await?;
    assert_eq!(people::person(plugin.id, events[1].site, user_token).await?, None);
    app.delete(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(app::modules::plugins::models::PersonToken::query().count().await?, 0);

    Ok(())
}

/// A plugin emails from an event and, a minute later, the person it was about, by token; it can't
/// email an address of its own choosing, send from its public pages, or go over its limits, and its
/// page shows all of it.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_16_code_sends_template_email_within_its_limits(app: Application) -> laravel::Result<()> {
    use app::modules::email::sending::DeliverEmail;
    use app::modules::plugins::models::{Deferred, PluginMail};
    use laravel::model::update;

    app::modules::email::starters::ensure_for_site().await?;
    let admin = admin().await?;
    let mut manifest = greedy_manifest(&["people", "mail", "defer"]);
    manifest["code"]["events"] = json!(["contact.received"]);
    manifest["code"]["mail"] = json!({ "to": ["staff", "person"] });
    manifest["code"]["screens"] = json!([{ "path": "", "label": "Greedy" }]);
    let plugin = install_unsigned(&app, &admin, greedy_package(&manifest), "greedy").await?;

    // Before it's switched on, its page says whom it may email and how much.
    app.get(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("mail.to", json!(["staff", "person"]))
        .equals("mail.perHour", 200)
        .equals("mail.perDay", 1000);
    switch_on(&app, &admin, &plugin).await;

    let queue = laravel::queue::fake();
    let issued = laravel::now().timestamp().as_second() - 10;
    app.post("/contact")
        .json(json!({
            "name": "Ada",
            "email": "ada@example.com",
            "message": "Hello, a question about prices.",
            "website": "",
            "form_token": laravel::crypt::encrypt_string(&issued.to_string())?,
        }))
        .await
        .assert_redirect();
    let event = {
        let pushed = queue.pushed::<PluginEvent>();
        let event = pushed[0].job();
        (event.plugin.clone(), event.site, event.event.clone(), event.data.clone())
    };
    let heard = || PluginEvent {
        plugin: event.0.clone(),
        site: event.1,
        event: event.2.clone(),
        data: event.3.clone(),
    };
    app.job(heard()).await.assert_succeeded();

    // Staff hear about it; the address it chose itself is refused and logged.
    let to = |queue: &laravel::queue::QueueFake| -> Vec<String> {
        queue.pushed::<DeliverEmail>().iter().map(|job| job.job().to.clone()).collect()
    };
    assert_eq!(to(&queue), vec![admin.email.clone()]);
    let refused = PluginMail::query().filter(PluginMail::status.eq("refused")).get().await?;
    assert_eq!(refused.len(), 1);
    assert!(refused[0].error.as_deref().unwrap_or_default().contains("\"address\""), "{refused:?}");

    // A minute later it thanks Ada through her token, once.
    let mut later = Deferred::query().first().await?.expect("a call put off");
    assert_eq!(later.name, "thank");
    app.command("plugins:deferred").await.assert_successful();
    assert_eq!(to(&queue).len(), 1, "not due yet");
    update!(later { due_at: laravel::now().timestamp() }).await?;
    app.command("plugins:deferred").await.assert_successful();
    assert_eq!(to(&queue), vec![admin.email.clone(), "ada@example.com".to_owned()]);
    assert_eq!(Deferred::query().count().await?, 0);

    // Its public pages can't send.
    app.get("/plugins/greedy/mail")
        .await
        .assert_status(403)
        .assert_see("page sections, which anyone can call");

    // Nor can its screen just by being shown, which a link from anywhere can do: only its button.
    app.get("/admin/plugins/greedy/screens")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("screen.title", |title: String| title.contains("send it from a form or a button"));
    assert_eq!(to(&queue).len(), 2);
    app.post("/admin/plugins/greedy/screens/send")
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_redirect_to("/admin/plugins/greedy/screens");
    assert_eq!(to(&queue).len(), 3);

    // Over the limit the admin set, it's refused.
    app.put(format!("/admin/plugins/{}/mail-limits", plugin.id))
        .acting_as(&admin)
        .json(json!({ "per_hour": 2, "per_day": 10 }))
        .await
        .assert_redirect();
    app.job(heard()).await.assert_succeeded();
    assert_eq!(to(&queue).len(), 3);
    let over = PluginMail::query()
        .filter(PluginMail::status.eq("refused"))
        .filter(PluginMail::error.like("%limit of 2 emails an hour%"))
        .count()
        .await?;
    assert_eq!(over, 1);
    app.get(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("mail.perHour", 2)
        .equals("mail.sentToday", 3)
        .equals("mail.refusedToday", 3);

    // Switching it off drops what it put off.
    assert_eq!(Deferred::query().count().await?, 1);
    app.put(format!("/admin/plugins/{}/site", plugin.id))
        .acting_as(&admin)
        .json(json!({ "enabled": false }))
        .await
        .assert_redirect();
    assert_eq!(Deferred::query().count().await?, 0);
    drop(queue);

    Ok(())
}

/// A plugin built for the first version of the interface (cms:plugin@1.0.0) installs and runs.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_17_plugins_built_for_1_0_still_work(app: Application) -> laravel::Result<()> {
    let wasm = std::fs::read(format!("{}/modules/plugins/tests/fixtures/greedy-1.0.0.wasm", app::ROOT))?;
    let files = BTreeMap::from([
        ("plugin.json".to_owned(), greedy_manifest(&[]).to_string().into_bytes()),
        ("plugin.wasm".to_owned(), package::componentize(wasm).unwrap()),
    ]);
    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, package::pack(&files, None).unwrap(), "greedy").await?;
    switch_on(&app, &admin, &plugin).await;
    create!(Page::factory().published() { title: "Old", slug: "old", body: "```greedy
hello
```" }).await?;
    app.get("/pages/old")
        .await
        .assert_inertia()
        .satisfies("bodyHtml", |html: String| html.contains("<p>Fine: hello</p>"));
    Ok(())
}

/// On the day a countdown's date comes, the example emails staff once.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_18_the_example_emails_staff_on_the_day(app: Application) -> laravel::Result<()> {
    use app::modules::email::sending::DeliverEmail;

    app::modules::email::starters::ensure_for_site().await?;
    let bytes = countdown_package(&app, "18").await?;
    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, bytes, "countdown").await?;
    app.get(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("mail.to", json!(["staff"]));
    switch_on(&app, &admin, &plugin).await;
    let today = laravel::now().timestamp().strftime("%Y-%m-%d").to_string();
    app.post("/admin/plugins/countdown/screens/add")
        .acting_as(&admin)
        .json(json!({ "title": "Launch", "date": today }))
        .await
        .assert_redirect();

    let queue = laravel::queue::fake();
    app.command("plugins:schedule daily").await.assert_successful();
    app.command("plugins:schedule daily").await.assert_successful();
    let sent = queue.pushed::<DeliverEmail>();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].job().to, admin.email);
    assert_eq!(sent[0].job().subject, "Launch is today");
    Ok(())
}

/// A call put off with data that names a person by token is in their data export, and goes with
/// their account.
#[cfg(module = "accounts")]
#[laravel::test]
async fn plugins_19_calls_put_off_about_a_person_follow_their_data(app: Application) -> laravel::Result<()> {
    use app::events::Person;
    use app::modules::plugins::models::Deferred;
    use app::modules::plugins::people;

    let ada = User::factory().create().await?;
    let site = app::support::sites::current_id();
    let token = people::token_for(7, site, &Person::User(ada.id)).await?;
    create!(Deferred {
        plugin_id: 7,
        site_id: site,
        name: "welcome",
        data: json!({ "user": token }).to_string(),
        due_at: (laravel::now() + 1.hours()).timestamp(),
    })
    .await?;
    create!(Deferred {
        plugin_id: 7,
        site_id: site,
        name: "other",
        data: "{}",
        due_at: (laravel::now() + 1.hours()).timestamp(),
    })
    .await?;

    let export = app
        .get("/settings/account/export")
        .acting_as(&ada)
        .with_session(app::testing::sudo())
        .await;
    let data: serde_json::Value = serde_json::from_str(&export.text())?;
    assert_eq!(data["modules"]["plugins"][0]["later"], "welcome");
    app::modules::forget(&ada).await?;
    let left: Vec<String> = Deferred::query().get().await?.into_iter().map(|call| call.name).collect();
    assert_eq!(left, vec!["other".to_owned()]);
    Ok(())
}

/// The auto-email example sends a template by its rules: to the person an event is about, to staff
/// after a delay, and to subscribers in a post's language when it goes live, once.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_20_the_auto_email_example_sends_by_its_rules(app: Application) -> laravel::Result<()> {
    use app::modules::email::models::{Send, Suppression};
    use app::modules::email::sending::{DeliverEmail, address_hash};
    use app::modules::newsletter::audiences::SendToAudience;
    use app::modules::plugins::models::Deferred;
    use laravel::model::update;

    // No one has opened Admin → Email: the plugin still finds the starter templates.
    let bytes = example_package(&app, "auto-email", "auto_email", "20").await?;
    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, bytes, "auto-email").await?;
    app.get(format!("/admin/plugins/{}", plugin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("mail.to", json!(["person", "staff", "audience"]));
    switch_on(&app, &admin, &plugin).await;
    app.get("/admin").acting_as(&admin).await.assert_inertia().missing("cards.plugins");

    let screen = "/admin/plugins/auto-email/screens";
    app.get(screen)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("screen.title", "Automated email")
        .equals("screen.sections.0.empty", "No rules yet.");
    app.post(format!("{screen}/add"))
        .acting_as(&admin)
        .json(json!({ "name": "", "trigger": "contact.received" }))
        .await
        .assert_invalid(&["name"]);
    app.post(format!("{screen}/add"))
        .acting_as(&admin)
        .json(json!({ "name": "Later", "trigger": "contact.received", "to": "staff", "template": "message", "delay": 31, "unit": "days" }))
        .await
        .assert_invalid(&["delay"]);
    for rule in [
        json!({ "name": "Thanks", "trigger": "contact.received", "to": "person", "template": "message", "delay": 0 }),
        json!({ "name": "Tell staff", "trigger": "contact.received", "to": "staff", "template": "message", "delay": "1", "unit": "hours" }),
        json!({ "name": "New post", "trigger": "page.went_live", "only": "post", "to": "subscribers:language", "template": "newsletter", "delay": 30 }),
    ] {
        app.post(format!("{screen}/add"))
            .acting_as(&admin)
            .json(rule)
            .await
            .assert_redirect_to(screen);
    }
    app.get(screen)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("screen.sections.0.rows.1.5", "1 h")
        .equals("screen.sections.0.rows.2.5", "30 min")
        .equals("screen.sections.0.rows.2.3", "Newsletter subscribers in its language")
        .equals("screen.sections.0.rows.2.6", "On");

    // Someone writes in: they're thanked at once, and staff hear an hour later, but not a staff
    // member whose address bounced.
    let bounced = self::admin().await?;
    Suppression::add(&address_hash(&bounced.email), "all", "bounced", "postmark").await?;
    let queue = laravel::queue::fake();
    let issued = laravel::now().timestamp().as_second() - 10;
    app.post("/contact")
        .json(json!({
            "name": "Ada",
            "email": "ada@example.com",
            "message": "Hello, a question about prices.",
            "website": "",
            "form_token": laravel::crypt::encrypt_string(&issued.to_string())?,
        }))
        .await
        .assert_redirect();
    let run_events = async |queue: &laravel::queue::QueueFake, from: usize| {
        for pushed in queue.pushed::<PluginEvent>().iter().skip(from) {
            let event = pushed.job();
            app.job(PluginEvent {
                plugin: event.plugin.clone(),
                site: event.site,
                event: event.event.clone(),
                data: event.data.clone(),
            })
            .await
            .assert_succeeded();
        }
    };
    run_events(&queue, 0).await;
    let to = |queue: &laravel::queue::QueueFake| -> Vec<String> {
        queue.pushed::<DeliverEmail>().iter().map(|job| job.job().to.clone()).collect()
    };
    assert_eq!(to(&queue), vec!["ada@example.com".to_owned()]);
    // Nothing of its own to open, so the button leads to the site.
    assert!(queue.pushed::<DeliverEmail>()[0].job().text.contains("Visit the site"));
    let mut waiting = Deferred::query().first().await?.expect("a call put off");
    assert!(waiting.due_at > laravel::now().timestamp() + 59.minutes());
    update!(waiting { due_at: laravel::now().timestamp() }).await?;
    app.command("plugins:deferred").await.assert_successful();
    assert_eq!(to(&queue), vec!["ada@example.com".to_owned(), admin.email.clone()]);
    let suppressed = Send::query().filter(Send::status.eq("suppressed")).get().await?;
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0].source, "plugin:auto-email");

    // A page isn't a post, so it isn't announced. A post is, half an hour after it's published
    // (by hand, or when its scheduled time comes), once, to subscribers in its language; an edit
    // isn't news.
    let events = queue.pushed::<PluginEvent>().len();
    create!(Page::factory().published() { title: "About", slug: "about" }).await?;
    let mut news = create!(Page::factory().published() { title: "News", slug: "news", content_type: "post" }).await?;
    update!(news { title: "News!" }).await?;
    cms_module_pages::events::PageWentLive { page: news.clone() }.dispatch().await?;
    let mut later = create!(Page::factory() { title: "Later", slug: "later", content_type: "post" }).await?;
    update!(later {
        status: cms_module_pages::models::PageStatus::Published,
        published_at: Some(laravel::now().timestamp()),
    })
    .await?;
    run_events(&queue, events).await;
    assert!(queue.pushed::<SendToAudience>().is_empty());
    for mut call in Deferred::query().get().await? {
        update!(call { due_at: laravel::now().timestamp() }).await?;
    }
    app.command("plugins:deferred").await.assert_successful();
    let sent = queue.pushed::<SendToAudience>();
    let titles: Vec<String> = sent
        .iter()
        .map(|job| serde_json::from_str::<serde_json::Value>(&job.job().data).unwrap()["title"].to_string())
        .collect();
    assert_eq!(titles, vec!["\"News!\"", "\"Later\""]);
    assert_eq!(sent[0].job().audience, "newsletter:en");
    assert_eq!(sent[0].job().template, "newsletter");
    drop(queue);

    // Switched off, a rule sends nothing; the overview card counts the rules on and what was sent.
    app.post(format!("{screen}/toggle/rule-1"))
        .acting_as(&admin)
        .await
        .assert_redirect_to(screen);
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("cards.plugins.cards.0.key", "auto-email")
        .equals("cards.plugins.cards.0.card.sections.0.items.0.value", "2")
        .equals("cards.plugins.cards.0.card.sections.0.items.1.value", "4");
    Ok(())
}

/// An auto-email rule for staff can go only to those with one permission; a key that isn't shaped
/// like a permission is refused when the rule is added.
#[laravel::test(app = unsigned_allowed)]
async fn plugins_23_auto_email_mails_staff_with_a_permission(app: Application) -> laravel::Result<()> {
    use app::modules::email::sending::DeliverEmail;

    let bytes = example_package(&app, "auto-email", "auto_email", "23").await?;
    let admin = admin().await?;
    let plugin = install_unsigned(&app, &admin, bytes, "auto-email").await?;
    switch_on(&app, &admin, &plugin).await;
    let forms = staff_with(&["admin.access", "forms.manage"]).await?;
    let other = staff_with(&["admin.access"]).await?;

    let screen = "/admin/plugins/auto-email/screens";
    app.post(format!("{screen}/add"))
        .acting_as(&admin)
        .json(json!({ "name": "Forms", "trigger": "contact.received", "to": "staff", "permission": "Forms Manage!", "template": "message", "delay": 0 }))
        .await
        .assert_invalid(&["permission"]);
    app.post(format!("{screen}/add"))
        .acting_as(&admin)
        .json(json!({ "name": "Forms", "trigger": "contact.received", "to": "staff", "permission": "forms.manage", "template": "message", "delay": 0 }))
        .await
        .assert_redirect_to(screen);
    app.get(screen)
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("screen.sections.0.rows.0.3", "Staff with forms.manage");

    let queue = laravel::queue::fake();
    let issued = laravel::now().timestamp().as_second() - 10;
    app.post("/contact")
        .json(json!({
            "name": "Ada",
            "email": "ada@example.com",
            "message": "Hello, a question about prices.",
            "website": "",
            "form_token": laravel::crypt::encrypt_string(&issued.to_string())?,
        }))
        .await
        .assert_redirect();
    for pushed in queue.pushed::<PluginEvent>() {
        let event = pushed.job();
        app.job(PluginEvent {
            plugin: event.plugin.clone(),
            site: event.site,
            event: event.event.clone(),
            data: event.data.clone(),
        })
        .await
        .assert_succeeded();
    }
    let to: Vec<String> = queue.pushed::<DeliverEmail>().iter().map(|job| job.job().to.clone()).collect();
    assert!(to.contains(&forms.email));
    assert!(!to.contains(&other.email));
    Ok(())
}

/// Every request to a plugin's pages runs its code, so each visitor gets a limit there.
#[laravel::test]
async fn plugins_21_visitors_cant_run_plugin_pages_without_end(app: Application) {
    // The limit frees a request every second; a slow run mustn't get one back.
    app.freeze_time();
    for _ in 0..app::modules::plugins::PAGE_REQUESTS_PER_MINUTE {
        app.get("/plugins/nothing-here").await.assert_header_missing("retry-after");
    }
    app.get("/plugins/nothing-here/a").await.assert_status(429);
    app.get("/plugins/nothing-here").with_ip([203, 0, 113, 7]).await.assert_header_missing("retry-after");
}

fn trusting_and_unsigned() -> Application {
    app::testing::configure()
        .with_env("PLUGINS_TRUSTED_KEYS", package::public_key(SECRET).unwrap())
        .with_env("PLUGINS_ALLOW_UNSIGNED", "true")
        .create()
}

/// A signed plugin's updates come from its signer: an unsigned one (or another key's) is refused,
/// so whoever can upload can't swap its code for their own.
#[laravel::test(app = trusting_and_unsigned)]
async fn plugins_22_a_signed_plugin_takes_updates_only_from_its_signer(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let plugin = install(&app, &admin, signed(&manifest())).await?;

    let mut newer = manifest();
    newer["version"] = json!("1.1.0");
    app.post("/admin/plugins")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(package::pack(&files(&newer), None).unwrap(), "notice.cmsplugin"))
        .await
        .assert_invalid(&["file"]);
    assert_eq!(plugin.fresh().await?.unwrap().version, "1.0.0");

    app.post("/admin/plugins")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(signed(&newer), "notice.cmsplugin"))
        .await
        .assert_redirect();
    assert_eq!(plugin.fresh().await?.unwrap().version, "1.1.0");

    Ok(())
}
