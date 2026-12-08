use std::sync::LazyLock;

use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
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
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fonts-manifest.json"),
            ),
            ("INERTIA_SSR", "false"),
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

/// sqlx panics building a URL from a drive-letter path like `G:\app\test.sqlite`, so on Windows the
/// test database is addressed through the equivalent device path `//./G:/app/test.sqlite`...
static TEST_DATABASE_URL: LazyLock<String> = LazyLock::new(|| {
    let path = format!("{}/storage/app/testing.sqlite", env!("CARGO_MANIFEST_DIR")).replace('\\', "/");

    if cfg!(windows) {
        format!("sqlite:////./{path}?{SQLITE_OPTIONS}")
    } else {
        format!("sqlite://{path}?{SQLITE_OPTIONS}")
    }
});

/// Each test borrows a numbered copy of the database. A test can take a copy just released by one
/// whose connection is still rolling back in the background, so its first write waits for that
/// rollback. SQLite's default 5-second busy timeout ran out on busy CI runners, failing random tests
/// at boot ("the SQLite database is locked"), so tests wait longer. WAL keeps readers from waiting.
const SQLITE_OPTIONS: &str = "mode=rwc&journal_mode=wal&busy_timeout=30000";
