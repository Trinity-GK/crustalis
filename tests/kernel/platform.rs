use app::models::{AuditLog, User};
use laravel::model::create;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

fn database_sessions() -> Application {
    app::testing::configure()
        .with_env("SESSION_DRIVER", "database")
        .create()
}

fn health_app() -> Application {
    app::testing::configure()
        .with_env("HEALTH_TOKEN", "health-secret")
        .create()
}

// --- Audit log ----------------------------------------------------------------------------------

#[laravel::test]
async fn audit_1_sign_ins_and_failures_are_recorded(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await;
    app.post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    app.assert_database_has("audit_logs", json!({ "event": "auth.failed" }))
        .await;
    app.assert_database_has("audit_logs", json!({ "event": "auth.login", "actor_id": user.id }))
        .await;

    let entry = AuditLog::first_where(AuditLog::event.eq("auth.login")).await?.unwrap();
    assert!(entry.ip_address.is_some(), "the client's IP is recorded");

    Ok(())
}

// --- Password confirmation ("sudo mode") ---------------------------------------------------------

// --- Sessions and devices ------------------------------------------------------------------------

#[laravel::test(app = database_sessions)]
async fn sess_3_turning_on_2fa_signs_out_other_devices(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;
    let login = || {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", PASSWORD)])
    };
    let phone = login().await;
    let intruder = login().await;

    app.post("/settings/two-factor")
        .with_cookies_from(&phone)
        .form([("current_password", PASSWORD)])
        .await
        .assert_redirect();
    let pending = User::find_or_fail(user.id).await?;
    let secret = pending.two_factor_secret.as_ref().unwrap();
    let now = u64::try_from(laravel::now().timestamp().as_second()).unwrap();
    let code = app::support::two_factor::code_at(secret, now)?;

    app.post("/settings/two-factor/confirmation")
        .with_cookies_from(&phone)
        .form([("code", code.as_str())])
        .await
        .assert_redirect();

    app.get("/dashboard")
        .with_cookies_from(&intruder)
        .await
        .assert_redirect_to("/login");
    app.get("/dashboard").with_cookies_from(&phone).await.assert_ok();
    assert!(User::find_or_fail(user.id).await?.remember_token.is_none());

    Ok(())
}

// --- Roles and permissions -----------------------------------------------------------------------

// --- Settings, SEO, health -----------------------------------------------------------------------

#[laravel::test]
async fn health_1_is_hidden_without_a_token(app: Application) {
    app.get("/health").await.assert_not_found();
}

#[laravel::test(app = health_app)]
async fn health_2_reports_checks_to_operators(app: Application) {
    app.get("/health")
        .header("authorization", format!("Bearer {}", "wrong"))
        .await
        .assert_unauthorized();

    app.get("/health")
        .header("authorization", format!("Bearer {}", "health-secret"))
        .await
        .assert_ok()
        .assert_json_path("status", "ok")
        .assert_json_path("checks.database.status", "ok")
        .assert_json_path("checks.storage.status", "ok");
}

// --- API tokens ----------------------------------------------------------------------------------

// --- Impersonation -------------------------------------------------------------------------------

// --- Translations --------------------------------------------------------------------------------

#[laravel::test]
async fn i18n_2_the_language_follows_the_browser_then_the_visitor(app: Application) {
    app.get("/login")
        .header("accept-language", "ja-JP,ja;q=0.9")
        .await
        .assert_inertia()
        .equals("locale", "ja");

    let chosen = app.put("/locale").form([("locale", "en")]).await;
    chosen.assert_redirect();

    app.get("/login")
        .header("accept-language", "ja-JP,ja;q=0.9")
        .with_cookies_from(&chosen)
        .await
        .assert_inertia()
        .equals("locale", "en");

    app.put("/locale")
        .form([("locale", "xx")])
        .await
        .assert_invalid(&["locale"]);
}

// --- System --------------------------------------------------------------------------------------

/// A page prop named like a shared one replaces it on that page: `messages` there loses the
/// interface strings, `status` shows as a toast, `modules` empties the sidebar. Every
/// `props! { … }` in the kernel and the modules is checked against `SharedProps`.
#[test]
fn page_props_never_shadow_shared_props() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let middleware = std::fs::read_to_string(root.join("src/http/middleware/handle_inertia_requests.rs")).unwrap();
    let start = middleware.find("pub struct SharedProps {").unwrap();
    let body = &middleware[start..start + middleware[start..].find("\n}").unwrap()];
    let shared: Vec<String> = body
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.starts_with("//") && !line.starts_with('#'))
        .filter_map(|line| line.split_once(':').map(|(name, _)| camel(name.trim())))
        .collect();
    assert!(shared.contains(&"messages".to_owned()) && shared.contains(&"modules".to_owned()));

    let mut files = Vec::new();
    collect_rust_files(&root.join("src"), &mut files);
    for module in std::fs::read_dir(root.join("modules")).unwrap().flatten() {
        collect_rust_files(&module.path().join("src"), &mut files);
    }

    let mut clashes = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        for (at, _) in text.match_indices("props! {") {
            for key in prop_keys(&text[at + "props! {".len()..]) {
                if shared.contains(&key) {
                    clashes.push(format!("{}: {key}", file.display()));
                }
            }
        }
    }
    assert!(clashes.is_empty(), "page props named like shared props: {clashes:?}");
}

fn collect_rust_files(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// The keys of a `props! {` body: `"key" => value` or a variable's own name.
fn prop_keys(body: &str) -> Vec<String> {
    let (mut keys, mut item, mut depth, mut in_string) = (Vec::new(), String::new(), 0i32, false);
    for c in body.chars() {
        match c {
            '"' => in_string = !in_string,
            '(' | '[' | '{' if !in_string => depth += 1,
            ')' | ']' if !in_string => depth -= 1,
            '}' if !in_string && depth == 0 => {
                keys.extend(key_of(&item));
                return keys;
            }
            '}' if !in_string => depth -= 1,
            ',' if !in_string && depth == 0 => {
                keys.extend(key_of(&item));
                item.clear();
                continue;
            }
            _ => {}
        }
        item.push(c);
    }
    keys
}

fn key_of(item: &str) -> Option<String> {
    let item = item.trim();
    match item.split_once("=>") {
        Some((key, _)) => Some(key.trim().trim_matches('"').to_owned()),
        None if !item.is_empty() => Some(item.to_owned()),
        None => None,
    }
}

fn camel(snake: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for c in snake.chars() {
        match c {
            '_' => upper = true,
            c if upper => {
                out.extend(c.to_uppercase());
                upper = false;
            }
            c => out.push(c),
        }
    }
    out
}

/// Content cached by one build isn't served by the next: a deploy that changes what's built from
/// the same content shows at once.
#[laravel::test]
async fn content_cache_1_entries_belong_to_the_build_that_made_them(_app: Application) -> laravel::Result<()> {
    use app::support::{builds, content_cache, sites};

    let made: i64 = content_cache::remember("answer", async || laravel::Result::Ok(42)).await?;
    assert_eq!(made, 42);

    let key = format!("content:{}:0:{}:answer", sites::current_id(), builds::binary());
    assert_eq!(laravel::cache::get::<i64>(&key).await?, Some(42));
    let other_build = format!("content:{}:0:1:1:answer", sites::current_id());
    assert_eq!(laravel::cache::get::<i64>(&other_build).await?, None);

    Ok(())
}
