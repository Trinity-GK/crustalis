use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::model::create;

use crate::models::{Role, User};

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    for_testing(crate::configure())
}

/// `app` set up for tests: the overrides below, and a fresh database per test. The site's own
/// `testing::configure` passes its application (the kernel plus its modules) through this.
pub fn for_testing(app: ApplicationBuilder) -> ApplicationBuilder {
    app.for_testing(crate::ROOT)
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("APP_ROLE", "all"),
            ("DATABASE_URL", TEST_DATABASE_URL.as_str()),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            // A fixed font manifest (Inter and Lora), so tests don't depend on a build.
            (
                "FONTS_MANIFEST",
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/fonts-manifest.json"),
            ),
            ("INERTIA_SSR", "false"),
            // The insights module counts requests in one buffer per process, which any test's
            // request would write to its own database; its tests switch it on.
            ("INSIGHTS_ENABLED", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("PASSWORD_BREACH_CHECK", "false"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}

/// A test application with the module `name` switched on or off through `<NAME>_ENABLED`.
pub fn with_module(name: &str, enabled: bool) -> ApplicationBuilder {
    configure().with_env(format!("{}_ENABLED", name.to_uppercase()), enabled.to_string())
}

/// A staff user with two-factor set up, in a new role granting exactly `permissions` (core or module
/// keys, such as `"admin.access"` or `"reviews.manage"`).
pub async fn staff_with(permissions: &[&str]) -> laravel::Result<User> {
    static ROLES: AtomicUsize = AtomicUsize::new(0);
    // The factory keeps a `&'static` role key; a few leaked strings per test run are fine.
    let key: &'static str = format!("test-role-{}", ROLES.fetch_add(1, Ordering::Relaxed)).leak();
    let permissions = serde_json::to_string(permissions)?;

    create!(Role {
        key,
        name: key,
        permissions,
    })
    .await?;

    User::factory().role(key).with_two_factor().create().await
}

/// Session values for a password confirmed just now ("sudo mode"), for `.with_session(...)`.
pub fn sudo() -> serde_json::Value {
    serde_json::json!({ "auth": { "password_confirmed_at": laravel::now().timestamp().as_second() } })
}

/// Stores a module setting directly, as if staff had saved it in the admin.
pub async fn set_module_setting(module: &str, key: &'static str, value: &str) -> laravel::Result<()> {
    crate::modules::settings::save(module, &BTreeMap::from([(key, value.to_owned())])).await
}

/// `TEST_DATABASE_URL` when it's set, such as a Postgres server (`npm run test:postgres`); otherwise
/// a SQLite file. sqlx panics building a URL from a drive-letter path like `G:\app\test.sqlite`, so
/// on Windows that file is addressed through the equivalent device path `//./G:/app/test.sqlite`...
static TEST_DATABASE_URL: LazyLock<String> = LazyLock::new(|| {
    if let Ok(url) = std::env::var("TEST_DATABASE_URL")
        && !url.is_empty()
    {
        return url;
    }
    let path = format!("{}/storage/app/testing.sqlite", crate::ROOT).replace('\\', "/");

    if cfg!(windows) {
        format!("sqlite:////./{path}?{SQLITE_OPTIONS}")
    } else {
        format!("sqlite://{path}?{SQLITE_OPTIONS}")
    }
});

/// The ending of a backup of the test database's kind, and of the other kind: `(".sqlite", ".dump")`
/// on SQLite, the other way round on PostgreSQL.
pub fn backup_kinds() -> (&'static str, &'static str) {
    match TEST_DATABASE_URL.starts_with("postgres") {
        true => (".dump", ".sqlite"),
        false => (".sqlite", ".dump"),
    }
}

/// Each test borrows a numbered copy of the database. A test can take a copy just released by one
/// whose connection is still rolling back in the background, so its first write waits for that
/// rollback. SQLite's default 5-second busy timeout ran out on busy CI runners, failing random tests
/// at boot ("the SQLite database is locked"), so tests wait longer. WAL keeps readers from waiting.
const SQLITE_OPTIONS: &str = "mode=rwc&journal_mode=wal&busy_timeout=30000";
