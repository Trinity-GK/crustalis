//! Production operations: off-site and encrypted backups, health checks for monitors, the
//! scheduler's heartbeat and error reporting. Object storage and the outside services are fakes.

use app::support::{backups, deployment_checks, error_reporting};
use laravel::http::client;
use laravel::storage;
use laravel::testing::prelude::*;

/// 32 bytes, base64: a key for tests only.
const KEY: &str = "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=";

fn offsite_encrypted() -> Application {
    app::testing::configure()
        .with_envs([
            ("BACKUP_DISK", "local"),
            ("BACKUP_OFFSITE_DISK", "backups"),
            ("BACKUP_S3_BUCKET", "cms-offsite"),
            ("BACKUP_S3_ENDPOINT", "https://s3.example.test"),
            ("BACKUP_S3_KEY", "test-key"),
            ("BACKUP_S3_SECRET", "test-secret"),
            ("BACKUP_KEEP", "2"),
            ("BACKUP_ENCRYPTION_KEY", KEY),
        ])
        .create()
}

fn offsite_misconfigured() -> Application {
    app::testing::configure()
        .with_envs([
            ("BACKUP_DISK", "local"),
            ("BACKUP_OFFSITE_DISK", "nowhere"),
            ("BACKUP_ENCRYPTION_KEY", "too-short"),
        ])
        .create()
}

fn offsite_unreachable() -> Application {
    app::testing::configure()
        .with_envs([("BACKUP_DISK", "local"), ("BACKUP_OFFSITE_DISK", "nowhere")])
        .create()
}

fn monitored() -> Application {
    app::testing::configure()
        .with_envs([
            ("HEARTBEAT_URL", "https://hb.example.test/ping/secret-check-id"),
            ("HEALTH_ALLOWED_IPS", "0.0.0.0/0, ::/0"),
        ])
        .create()
}

fn health_for_one_address() -> Application {
    app::testing::configure()
        .with_env("HEALTH_ALLOWED_IPS", "203.0.113.7")
        .create()
}

fn reported() -> Application {
    app::testing::configure()
        .with_envs([
            ("SENTRY_DSN", "https://public-key@errors.example.test/42"),
            ("SENTRY_FRONTEND_SAMPLE_RATE", "0.5"),
            ("APP_DEBUG", "false"),
        ])
        .create()
}

fn reported_by_the_server_only() -> Application {
    app::testing::configure()
        .with_envs([
            ("SENTRY_DSN", "https://public-key@errors.example.test/42"),
            ("SENTRY_FRONTEND_SAMPLE_RATE", "0"),
            ("APP_DEBUG", "false"),
        ])
        .create()
}

// --- Backups -------------------------------------------------------------------------------------

#[laravel::test(app = offsite_encrypted)]
async fn ops_1_backups_are_encrypted_and_copied_off_site(_app: Application) -> laravel::Result<()> {
    let local = storage::fake("local")?;
    let offsite = storage::fake("backups")?;

    for day in ["20260101", "20260102", "20260103"] {
        let stored = backups::save(
            &format!("backup-{day}-000000-abc.sqlite"),
            b"the whole database".to_vec(),
        )
        .await?;
        assert_eq!(stored, format!("backup-{day}-000000-abc.sqlite.enc"));
    }

    // The same retention applies on both disks.
    for disk in [&local, &offsite] {
        disk.assert_missing("backups/backup-20260101-000000-abc.sqlite.enc")
            .await;
        disk.assert_exists("backups/backup-20260102-000000-abc.sqlite.enc")
            .await;
    }

    let names: Vec<String> = backups::list_offsite()
        .await?
        .into_iter()
        .map(|file| file.name)
        .collect();
    assert_eq!(
        names,
        [
            "backup-20260103-000000-abc.sqlite.enc",
            "backup-20260102-000000-abc.sqlite.enc"
        ]
    );

    // Neither copy is readable without the key, and the key opens them.
    let sealed = storage::disk("backups")?
        .get("backups/backup-20260103-000000-abc.sqlite.enc")
        .await?;
    assert!(!sealed.windows(8).any(|window| window == b"database"));
    let key: [u8; 32] = backups::config().key()?.unwrap();
    assert_eq!(backups::decrypt(&key, &sealed)?, b"the whole database");

    let status = backups::offsite_status().await.unwrap();
    assert!(status.ok);
    assert_eq!(status.name, "backup-20260103-000000-abc.sqlite.enc");
    assert_eq!(deployment_checks::offsite_warning().await, None);

    Ok(())
}

#[laravel::test(app = offsite_encrypted)]
async fn ops_1_encrypted_backups_restore_only_into_their_kind_of_database(app: Application) -> laravel::Result<()> {
    let _local = storage::fake("local")?;
    let _offsite = storage::fake("backups")?;
    let (_, other) = app::testing::backup_kinds();
    let name = format!("backup-20260101-000000-abc{other}");
    backups::save(&name, b"another database".to_vec()).await?;

    app.command_args(["backup:list", "--offsite"])
        .await
        .assert_successful()
        .assert_output_contains(&format!("{name}.enc"));

    app.command_args(["backup:restore", &format!("{name}.enc"), "--offsite", "--force"])
        .await
        .assert_failed()
        .assert_error_output_contains("another kind of database");

    Ok(())
}

#[laravel::test(app = offsite_misconfigured)]
async fn ops_1_a_broken_off_site_setup_is_flagged(_app: Application) -> laravel::Result<()> {
    let warnings = deployment_checks::warnings(&laravel::config()).join("\n");
    assert!(
        warnings.contains("BACKUP_OFFSITE_DISK=nowhere isn't a configured disk"),
        "{warnings}"
    );
    assert!(warnings.contains("BACKUP_ENCRYPTION_KEY"), "{warnings}");

    // A backup with an unusable key is refused rather than stored unencrypted.
    let _local = storage::fake("local")?;
    assert!(
        backups::save("backup-20260101-000000-abc.sqlite", b"dump".to_vec())
            .await
            .is_err()
    );

    Ok(())
}

#[laravel::test(app = offsite_unreachable)]
async fn ops_1_a_failed_upload_keeps_the_local_backup_and_is_reported(app: Application) -> laravel::Result<()> {
    let local = storage::fake("local")?;
    // The off-site disk doesn't exist, so every upload fails.
    let stored = backups::save("backup-20260101-000000-abc.sqlite", b"dump".to_vec()).await?;

    local.assert_exists(&format!("backups/{stored}")).await;
    let status = backups::offsite_status().await.unwrap();
    assert!(!status.ok);
    assert!(status.error.is_some());

    let warning = deployment_checks::offsite_warning().await.unwrap();
    assert!(warning.contains("couldn't be uploaded"), "{warning}");

    app.get("/up").await.assert_ok();

    Ok(())
}

// --- Health and heartbeat ------------------------------------------------------------------------

#[laravel::test]
async fn ops_2_liveness_is_public_and_says_nothing_else(app: Application) {
    let response = app.get("/up").await;
    response.assert_ok();

    let body = response.text();
    for detail in ["database", "sqlite", "version", "redis"] {
        assert!(!body.to_lowercase().contains(detail), "/up mentions {detail}: {body}");
    }
}

#[laravel::test(app = monitored)]
async fn ops_2_readiness_answers_allowed_addresses_without_a_token(app: Application) {
    app.get("/health")
        .await
        .assert_ok()
        .assert_json_path("status", "ok")
        .assert_header("cache-control", "no-store");
}

#[laravel::test(app = health_for_one_address)]
async fn ops_2_readiness_refuses_other_addresses(app: Application) {
    app.get("/health").await.assert_unauthorized();
}

#[laravel::test(app = monitored)]
async fn ops_2_the_scheduler_pings_the_heartbeat_url(app: Application) {
    let http = client::fake();

    app.command("heartbeat:ping").await.assert_successful();

    http.assert_sent(|request| request.url() == "https://hb.example.test/ping/secret-check-id");
}

#[laravel::test(app = monitored)]
async fn ops_2_a_failed_heartbeat_fails_without_leaking_the_url(app: Application) {
    let _http = client::fake().with("hb.example.test/*", 500);

    app.command("heartbeat:ping")
        .await
        .assert_failed()
        .assert_error_output_contains("HTTP 500")
        .assert_error_output_missing("secret-check-id");
}

#[laravel::test]
async fn ops_2_no_heartbeat_url_means_no_ping(app: Application) {
    let http = client::fake();

    app.command("heartbeat:ping").await.assert_successful();

    http.assert_sent_count(0);
}

// --- Error reporting -----------------------------------------------------------------------------

#[laravel::test(app = reported)]
async fn ops_3_browsers_may_report_to_the_dsn_origin_only_when_configured(app: Application) {
    let response = app.get("/login").await;

    response.assert_header_contains("content-security-policy", "https://errors.example.test");
    // The page's props carry the endpoint (JSON in HTML escapes its slashes).
    let page = response.text().replace(r"\/", "/");
    assert!(page.contains("errors.example.test/api/42/envelope/"), "{page}");
}

#[laravel::test(app = reported_by_the_server_only)]
async fn ops_3_without_frontend_reporting_the_csp_is_unchanged(app: Application) {
    let response = app.get("/login").await;

    let csp = response
        .header("content-security-policy")
        .unwrap_or_default()
        .to_owned();
    assert!(!csp.contains("errors.example.test"), "{csp}");
    assert!(!response.text().contains("errors.example.test"));
}

#[laravel::test]
async fn ops_3_server_errors_are_sent_scrubbed(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    let error = laravel::Error::msg("sync failed for ada@example.com with password=hunter2")
        .context("the newsletter export failed");

    let event = error_reporting::event(&error, "production", "site");
    let body = error_reporting::envelope(&event);
    error_reporting::send("https://errors.example.test/api/42/envelope/?sentry_key=k", body).await?;

    http.assert_sent(|request| {
        let body = String::from_utf8_lossy(request.body());
        body.contains("the newsletter export failed")
            && body.contains("[email]")
            && !body.contains("ada@example.com")
            && !body.contains("hunter2")
            && body.lines().count() == 3
    });

    Ok(())
}
