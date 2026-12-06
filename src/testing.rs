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
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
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
        format!("sqlite:////./{path}?mode=rwc")
    } else {
        format!("sqlite://{path}?mode=rwc")
    }
});
