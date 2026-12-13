use app::models::{AuditLog, Media, Page, PageRevision, PageStatus, Role, User};
use app::support::image_sizes::PrepareImageSizes;
use app::testing::sudo;
use laravel::http::client::{self, Attachment};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;

const PASSWORD: &str = "Correct-Horse-42";

async fn admin() -> laravel::Result<User> {
    create!(User::factory().admin().with_two_factor() { password: PASSWORD }).await
}

async fn role(key: &str, permissions: &str) -> laravel::Result<Role> {
    create!(Role {
        key,
        name: key,
        permissions,
    })
    .await
}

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

#[laravel::test]
async fn audit_2_admin_changes_are_recorded(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/pages")
        .acting_as(&editor)
        .form([
            ("title", "About"),
            ("slug", "about"),
            ("body", "Hi"),
            ("status", "draft"),
        ])
        .await
        .assert_redirect();

    app.assert_database_has(
        "audit_logs",
        json!({ "event": "page.created", "actor_id": editor.id, "subject_type": "page" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn audit_3_only_auditors_can_read_the_log(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let admin = admin().await?;

    app.get("/admin/audit").acting_as(&editor).await.assert_forbidden();
    app.get("/admin/audit").acting_as(&admin).await.assert_ok();

    Ok(())
}

// --- Password confirmation ("sudo mode") ---------------------------------------------------------

#[laravel::test]
async fn sudo_1_sensitive_actions_need_a_recent_password(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let user = User::factory().create().await?;
    let url = format!("/admin/users/{}", user.id);

    app.delete(&url)
        .acting_as(&admin)
        .header("referer", "/admin/users")
        .await
        .assert_redirect_to("/confirm-password");

    app.delete(&url)
        .acting_as(&admin)
        .header("accept", "application/json")
        .await
        .assert_status(423);

    app.assert_database_has("users", json!({ "id": user.id })).await;

    Ok(())
}

#[laravel::test]
async fn sudo_5_forms_ask_for_the_password_when_they_open(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let user = User::factory().create().await?;

    // Asked when the form opens, nothing typed is lost on the way to /confirm-password.
    for url in [
        "/admin/users/create".to_owned(),
        format!("/admin/users/{}/edit", user.id),
        "/admin/roles/create".to_owned(),
        "/admin/settings/email".to_owned(),
        "/admin/sites/create".to_owned(),
        "/admin/system".to_owned(),
        "/settings/account".to_owned(),
    ] {
        app.get(&url)
            .acting_as(&admin)
            .await
            .assert_redirect_to("/confirm-password");
        app.get(&url).acting_as(&admin).with_session(sudo()).await.assert_ok();
    }

    Ok(())
}

#[laravel::test]
async fn sudo_2_confirming_lasts_three_hours(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let user = User::factory().create().await?;

    app.post("/confirm-password")
        .acting_as(&admin)
        .form([("password", "wrong")])
        .await
        .assert_invalid(&["password"]);

    let confirmed = app
        .post("/confirm-password")
        .acting_as(&admin)
        .form([("password", PASSWORD)])
        .await;
    confirmed.assert_redirect();
    assert!(confirmed.session("auth.password_confirmed_at").is_some());

    let session = sudo();

    app.travel(2.hours());
    app.get(format!("/admin/users/{}/edit", user.id))
        .acting_as(&admin)
        .with_session(session.clone())
        .await
        .assert_ok();

    app.travel(2.hours());
    app.delete(format!("/admin/users/{}", user.id))
        .acting_as(&admin)
        .with_session(session)
        .header("referer", "/admin/users")
        .await
        .assert_redirect_to("/confirm-password");

    Ok(())
}

// --- Sessions and devices ------------------------------------------------------------------------

#[laravel::test(app = database_sessions)]
async fn sess_1_session_ids_never_reach_the_browser(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    let login = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    let page = app.get("/settings/sessions").with_cookies_from(&login).await;
    page.assert_ok();

    let ids: Vec<String> = laravel::db::table("sessions").pluck::<String>("id").await?;
    for id in ids {
        page.assert_dont_see(&id);
    }

    Ok(())
}

#[laravel::test(app = database_sessions)]
async fn sess_2_another_device_can_be_signed_out(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { password: PASSWORD }).await?;

    let phone = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;
    let laptop = app
        .post("/login")
        .form([("email", user.email.as_str()), ("password", PASSWORD)])
        .await;

    let ids: Vec<String> = laravel::db::table("sessions").pluck::<String>("id").await?;
    assert_eq!(ids.len(), 2);

    let laptop_hash = std::cell::RefCell::new(String::new());
    app.get("/settings/sessions")
        .with_cookies_from(&phone)
        .await
        .assert_inertia()
        .satisfies("sessions", |sessions: Vec<serde_json::Value>| {
            let other = sessions.iter().find(|session| session["isCurrent"] == false);
            *laptop_hash.borrow_mut() = other
                .and_then(|session| session["id"].as_str())
                .unwrap_or_default()
                .to_owned();
            other.is_some()
        });
    let laptop_hash = laptop_hash.into_inner();

    app.delete(format!("/settings/sessions/{laptop_hash}"))
        .with_cookies_from(&phone)
        .with_session(sudo())
        .await
        .assert_redirect();

    app.get("/dashboard")
        .with_cookies_from(&laptop)
        .await
        .assert_redirect_to("/login");
    app.get("/dashboard").with_cookies_from(&phone).await.assert_ok();

    Ok(())
}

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

#[laravel::test]
async fn perm_1_writers_can_draft_but_not_publish(app: Application) -> laravel::Result<()> {
    role("writer", r#"["admin.access","pages.view","pages.create","pages.edit"]"#).await?;
    let writer = User::factory().role("writer").with_two_factor().create().await?;

    app.post("/admin/pages")
        .acting_as(&writer)
        .form([
            ("title", "News"),
            ("slug", "news"),
            ("body", "Hi"),
            ("status", "published"),
        ])
        .await
        .assert_invalid(&["status"]);

    app.post("/admin/pages")
        .acting_as(&writer)
        .form([("title", "News"), ("slug", "news"), ("body", "Hi"), ("status", "draft")])
        .await
        .assert_redirect();

    app.get("/admin/media").acting_as(&writer).await.assert_forbidden();
    app.get("/admin/users").acting_as(&writer).await.assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn perm_2_nobody_can_grant_more_than_they_have(app: Application) -> laravel::Result<()> {
    role("manager", r#"["admin.access","users.manage"]"#).await?;
    let manager = create!(User::factory().role("manager").with_two_factor() { password: PASSWORD }).await?;
    let admin = admin().await?;

    app.post("/admin/users")
        .acting_as(&manager)
        .with_session(sudo())
        .form([
            ("name", "Sneaky"),
            ("email", "sneaky@example.com"),
            ("role", "admin"),
            ("password", PASSWORD),
            ("password_confirmation", PASSWORD),
        ])
        .await
        .assert_invalid(&["role"]);

    app.put(format!("/admin/users/{}", admin.id))
        .acting_as(&manager)
        .with_session(sudo())
        .form([("name", "Owned"), ("email", admin.email.as_str()), ("role", "user")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn perm_2_managers_cannot_take_over_each_other(app: Application) -> laravel::Result<()> {
    role("manager", r#"["admin.access","users.manage"]"#).await?;
    let manager = User::factory().role("manager").with_two_factor().create().await?;
    let colleague = User::factory().role("manager").with_two_factor().create().await?;
    let customer = User::factory().create().await?;

    app.delete(format!("/admin/users/{}/two-factor", colleague.id))
        .acting_as(&manager)
        .with_session(sudo())
        .await
        .assert_forbidden();
    app.put(format!("/admin/users/{}", colleague.id))
        .acting_as(&manager)
        .with_session(sudo())
        .form([("name", "Owned"), ("email", "mine@example.com"), ("role", "manager")])
        .await
        .assert_forbidden();
    assert!(User::find_or_fail(colleague.id).await?.has_two_factor());

    // Users with less power are still theirs to manage.
    app.put(format!("/admin/users/{}", customer.id))
        .acting_as(&manager)
        .with_session(sudo())
        .form([
            ("name", "Renamed"),
            ("email", customer.email.as_str()),
            ("role", "user"),
        ])
        .await
        .assert_redirect();
    assert_eq!(User::find_or_fail(customer.id).await?.name, "Renamed");

    Ok(())
}

#[laravel::test]
async fn perm_3_built_in_and_in_use_roles_cannot_be_deleted(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let editor_role = Role::first_where(Role::key.eq("editor")).await?.unwrap();
    let custom = role("support", r#"["admin.access"]"#).await?;
    User::factory().role("support").create().await?;

    for role in [editor_role.id, custom.id] {
        app.delete(format!("/admin/roles/{role}"))
            .acting_as(&admin)
            .with_session(sudo())
            .await
            .assert_forbidden();
    }

    Ok(())
}

// --- Trash and revisions ------------------------------------------------------------------------

#[laravel::test]
async fn page_8_deleting_moves_pages_to_a_trash(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let page = Page::factory().published().create().await?;

    app.delete(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();

    app.get(format!("/pages/{}", page.slug)).await.assert_not_found();
    assert!(page.fresh().await?.unwrap().is_trashed());

    app.put(format!("/admin/pages/trash/{}", page.id))
        .acting_as(&editor)
        .await
        .assert_redirect();
    app.get(format!("/pages/{}", page.slug)).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn page_8_the_trash_empties_itself_after_30_days(app: Application) -> laravel::Result<()> {
    let old = Page::factory().trashed().create().await?;
    app.travel(31.days());
    let recent = Page::factory().trashed().create().await?;

    app.command("cms:prune").await.assert_successful();

    assert!(old.fresh().await?.is_none());
    assert!(recent.fresh().await?.is_some());

    Ok(())
}

#[laravel::test]
async fn page_9_every_save_keeps_a_restorable_revision(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let page = create!(Page::factory() { title: "First title", body: "First body" }).await?;

    app.put(format!("/admin/pages/{}", page.id))
        .acting_as(&editor)
        .form([
            ("title", "Second title"),
            ("slug", page.slug.as_str()),
            ("body", "Second body"),
            ("status", "draft"),
        ])
        .await
        .assert_redirect();

    let revision = PageRevision::first_where(PageRevision::page_id.eq(page.id))
        .await?
        .unwrap();
    assert_eq!(revision.title, "First title");

    app.put(format!("/admin/pages/{}/revisions/{}", page.id, revision.id))
        .acting_as(&editor)
        .await
        .assert_redirect();

    let page = page.fresh().await?.unwrap();
    assert_eq!((page.title.as_str(), page.body.as_str()), ("First title", "First body"));
    assert_eq!(
        PageRevision::query()
            .filter(PageRevision::page_id.eq(page.id))
            .count()
            .await?,
        2,
        "restoring keeps the version it replaced"
    );

    Ok(())
}

// --- Media ---------------------------------------------------------------------------------------

#[laravel::test]
async fn media_1_only_real_images_are_accepted(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/media")
        .acting_as(&editor)
        .attach("file", Attachment::fake("notes.pdf", 10))
        .await
        .assert_invalid(&["file"]);

    app.post("/admin/media")
        .acting_as(&editor)
        .form([("alt", "A test image")])
        .attach("file", Attachment::fake_image("photo.png", 2000, 1000))
        .await
        .assert_redirect();
    // Resized copies are made when a page first asks for them, not all at once on upload.
    queue.assert_not_pushed::<PrepareImageSizes>();

    let media = Media::first_where(Media::original_name.eq("photo.png")).await?.unwrap();
    assert_eq!((media.width, media.height), (2000, 1000));

    let disk = laravel::storage::disk("public")?;
    for variant in ["original", "large", "thumb"] {
        assert!(disk.exists(&media.path(variant)).await?, "{variant} is stored");
    }

    Ok(())
}

#[laravel::test]
async fn media_5_documents_are_kept_when_their_content_matches_their_type(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/media")
        .acting_as(&editor)
        .attach(
            "file",
            Attachment::from_data(
                b"%PDF-1.7
%test"
                    .to_vec(),
                "Annual Report.pdf",
            ),
        )
        .await
        .assert_redirect();

    let media = Media::first_where(Media::original_name.eq("Annual Report.pdf"))
        .await?
        .unwrap();
    assert_eq!(media.mime, "application/pdf");
    assert!(media.urls().original.ends_with("/annual-report.pdf"));
    assert!(
        laravel::storage::disk("public")?
            .exists(&media.path("original"))
            .await?
    );

    for (name, bytes) in [
        ("page.html", b"<html><script>alert(1)</script>".to_vec()),
        ("logo.svg", b"<svg onload=alert(1)>".to_vec()),
        ("invoice.pdf", b"<html>not a pdf".to_vec()),
        ("data.csv", vec![0, 1, 2, 3]),
    ] {
        app.post("/admin/media")
            .acting_as(&editor)
            .attach("file", Attachment::from_data(bytes, name))
            .await
            .assert_invalid(&["file"]);
    }

    Ok(())
}

// --- Settings, SEO, health -----------------------------------------------------------------------

#[laravel::test]
async fn set_1_site_settings_change_the_site(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;

    app.put("/admin/settings")
        .acting_as(&admin)
        .form([
            ("site_name", "Acme News"),
            ("tagline", "Daily"),
            ("contact_email", "Hello@Acme.test"),
        ])
        .await
        .assert_redirect();

    app.get("/").await.assert_inertia().equals("appName", "Acme News");

    Ok(())
}

#[laravel::test]
async fn seo_1_the_sitemap_lists_only_live_pages(app: Application) -> laravel::Result<()> {
    let live = Page::factory().published().create().await?;
    let draft = Page::factory().create().await?;
    let trashed = Page::factory().published().trashed().create().await?;

    app.get("/sitemap.xml")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/xml")
        .assert_see(&format!("/pages/{}", live.slug))
        .assert_dont_see(&format!("/pages/{}", draft.slug))
        .assert_dont_see(&format!("/pages/{}", trashed.slug));

    app.get("/robots.txt")
        .await
        .assert_ok()
        .assert_see("Sitemap:")
        .assert_see("Disallow: /settings");

    Ok(())
}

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

#[laravel::test]
async fn imp_1_admins_can_view_the_site_as_a_customer(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let customer = User::factory().create().await?;

    let issued = app
        .post(format!("/admin/users/{}/impersonate", customer.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await;

    let location = issued
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap()
        .to_owned();
    let start = location
        .find("/impersonate/")
        .expect("redirects to the site's impersonation link");
    let path = location[start..].to_owned();

    let entered = app.get(&path).await;
    entered
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&customer);

    app.get(&path).await.assert_not_found();

    app.get("/settings/password")
        .with_cookies_from(&entered)
        .await
        .assert_forbidden();

    app.post("/impersonate/stop")
        .with_cookies_from(&entered)
        .await
        .assert_guest();

    app.assert_database_has(
        "audit_logs",
        json!({ "event": "impersonation.started", "actor_id": admin.id }),
    )
    .await;
    app.assert_database_has(
        "audit_logs",
        json!({ "event": "impersonation.stopped", "actor_id": admin.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn imp_2_staff_cannot_be_impersonated(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let editor = User::factory().editor().create().await?;

    app.post(format!("/admin/users/{}/impersonate", editor.id))
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_forbidden();

    Ok(())
}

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

#[laravel::test]
async fn sys_1_only_system_managers_see_jobs_and_backups(app: Application) -> laravel::Result<()> {
    let editor = User::factory().editor().with_two_factor().create().await?;
    let admin = admin().await?;

    app.get("/admin/system")
        .acting_as(&editor)
        .with_session(sudo())
        .await
        .assert_forbidden();
    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_ok();

    app.get("/admin/system/backups/..%2F..%2F.env")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn page_status_enum_is_shared(_app: Application) {
    assert_eq!(serde_json::to_value(PageStatus::Published).unwrap(), "published");
}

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

#[laravel::test]
async fn audit_4_the_log_is_filtered_by_any_kind_of_event_and_by_person(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    let other = User::factory().create().await?;
    for (event, actor) in [
        ("redirect.created", admin.id),
        ("webhook.created", other.id),
        ("page.created", admin.id),
    ] {
        create!(AuditLog {
            actor_id: Some(actor),
            event: event,
            description: event,
            properties: Some(json!({ "from": "/old" })),
            created_at: laravel::now(),
        })
        .await?;
    }

    app.get(format!("/admin/audit?actor={}", admin.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .contains("kinds", "redirect")
        .contains("kinds", "webhook")
        .has_count("logs.data", 2)
        .equals("filters.actorName", admin.name.clone())
        .equals("logs.data.0.properties.from", "/old");

    Ok(())
}

#[laravel::test]
async fn sys_2_failed_jobs_say_what_they_were(app: Application) -> laravel::Result<()> {
    let admin = admin().await?;
    laravel::db::table("failed_jobs")
        .insert(laravel::db::values! {
            job_id: "a1",
            connection: "database",
            queue: "default",
            payload: r#"{"version":1,"id":"a1","job":"app::jobs::SendNewsletter","data":{}}"#,
            error: "Connection refused\nat line 3",
            failed_at: laravel::now().timestamp(),
        })
        .await?;

    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("failed.0.name", "Send newsletter")
        .equals("failed.0.error", "Connection refused");

    Ok(())
}

#[laravel::test]
async fn role_4_the_roles_list_names_permissions_and_the_sidebar_names_the_role(
    app: Application,
) -> laravel::Result<()> {
    let admin = admin().await?;

    app.get("/admin/roles")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .satisfies("permissions", |permissions: Vec<serde_json::Value>| {
            permissions
                .iter()
                .any(|p| p["key"] == "pages.edit" && p["label"].as_str().is_some_and(|l| !l.is_empty()))
        })
        .equals("auth.role_name", "Admin");

    Ok(())
}

#[laravel::test]
async fn sys_3_a_newer_release_shows_on_system_and_the_overview(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.github.com/*",
        json!({
            "tag_name": "v99.1.0",
            "name": "99.1.0: Later",
            "html_url": "https://github.com/Trinity-GK/crustalis/releases/tag/v99.1.0",
            "published_at": "2027-01-01T00:00:00Z",
        }),
    );
    let admin = admin().await?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("update", serde_json::Value::Null);

    app.post("/admin/system/update-checks")
        .acting_as(&editor)
        .await
        .assert_forbidden();
    app.post("/admin/system/update-checks")
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("update.available", true)
        .equals("update.major", true)
        .equals("update.latest.version", "99.1.0")
        .equals("update.latest.name", "99.1.0: Later");
    app.get("/admin")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("update.latest.version", "99.1.0");
    app.get("/admin")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("update", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn sys_4_a_failed_update_check_says_why(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("api.github.com/*", client::failed_connection());
    let admin = admin().await?;

    app.post("/admin/system/update-checks")
        .acting_as(&admin)
        .await
        .assert_redirect();

    app.get("/admin/system")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_inertia()
        .equals("update.available", false)
        .equals("update.error", "The release list didn't answer.");

    Ok(())
}
