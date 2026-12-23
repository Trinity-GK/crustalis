use app::config::cms::Cms;
use app::config::schedule::ScheduleConfig;

use app::support::{backups, deployment_checks, server_schedule};
use laravel::storage;
use laravel::testing::prelude::*;

fn object_storage() -> Application {
    app::testing::configure()
        .with_envs([
            ("MEDIA_DISK", "s3"),
            ("MEDIA_URL", "https://cdn.example.com/"),
            ("BACKUP_DISK", "s3"),
            ("BACKUP_KEEP", "2"),
            ("AWS_BUCKET", "cms"),
        ])
        .create()
}

fn behind_cdns_in_production_mode() -> Application {
    app::testing::configure()
        .with_envs([
            ("APP_ROLE", "site"),
            ("APP_DEBUG", "false"),
            ("MEDIA_URL", "https://media.example.com/uploads"),
            ("ASSET_URL", "https://assets.example.com/"),
        ])
        .create()
}

fn shared_everything() -> Application {
    app::testing::configure()
        .with_envs([
            ("CACHE_STORE", "redis"),
            ("SESSION_DRIVER", "redis"),
            ("MEDIA_DISK", "s3"),
            ("AWS_BUCKET", "cms-media"),
            ("BACKUP_DISK", "backups"),
            ("BACKUP_BUCKET", "cms-backups"),
            ("APP_DEBUG", "false"),
        ])
        .create()
}

fn single_server() -> Application {
    app::testing::configure()
        .with_envs([
            ("CACHE_STORE", "memory"),
            ("SESSION_DRIVER", "file"),
            ("MEDIA_DISK", "public"),
            ("BACKUP_DISK", "local"),
        ])
        .create()
}

// --- Object storage and CDNs ---------------------------------------------------------------------

#[laravel::test(app = object_storage)]
#[cfg_attr(not(module = "admin"), allow(unused_variables))]
async fn dep_1_backups_go_to_the_backup_disk_and_only_the_newest_are_kept(app: Application) -> laravel::Result<()> {
    let bucket = storage::fake("s3")?;

    for name in [
        "backup-20200101-000000.sqlite",
        "backup-20210101-000000.sqlite",
        "backup-20220101-000000.sqlite",
    ] {
        backups::save(name, b"dump".to_vec()).await?;
    }

    bucket.assert_missing("backups/backup-20200101-000000.sqlite").await;
    bucket.assert_exists("backups/backup-20210101-000000.sqlite").await;
    bucket
        .assert_contents("backups/backup-20220101-000000.sqlite", b"dump")
        .await;

    let listed: Vec<String> = backups::list().await?.into_iter().map(|file| file.name).collect();
    assert_eq!(
        listed,
        ["backup-20220101-000000.sqlite", "backup-20210101-000000.sqlite"]
    );

    // Admin → System downloads them (the admin module).
    #[cfg(module = "admin")]
    {
        let admin = app::models::User::factory().admin().with_two_factor().create().await?;
        app.get("/admin/system/backups/backup-20220101-000000.sqlite")
            .acting_as(&admin)
            .with_session(app::testing::sudo())
            .await
            .assert_ok()
            .assert_header_contains("content-disposition", "backup-20220101-000000.sqlite");
    }

    Ok(())
}

#[laravel::test(app = behind_cdns_in_production_mode)]
async fn dep_2_the_content_security_policy_allows_the_cdns(app: Application) {
    app.get("/login")
        .await
        .assert_header_contains(
            "content-security-policy",
            // Modules that are on may add their own origins after these (the maps module's tiles).
            "img-src 'self' data: https://media.example.com https://assets.example.com",
        )
        .assert_header_contains("content-security-policy", "font-src 'self' https://assets.example.com;")
        .assert_header_contains("content-security-policy", "script-src 'nonce-");
}

#[laravel::test]
async fn dep_2_uploaded_media_may_be_cached_forever(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    disk.put("media/abc/thumb.webp", b"image".to_vec()).await?;

    app.get("/storage/media/abc/thumb.webp")
        .await
        .assert_ok()
        .assert_header("cache-control", "public, max-age=31536000, immutable");

    // Pages are per visitor: no CDN or shared proxy may keep them.
    app.get("/login")
        .await
        .assert_header("cache-control", "private, no-cache");

    Ok(())
}

#[laravel::test]
async fn sys_2_restores_need_a_matching_backup_and_a_yes(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let (mine, other) = app::testing::backup_kinds();
    let matching = format!("backup-20260101-000000-abc{mine}");
    let mismatched = format!("backup-20260101-000000-abc{other}");
    backups::save(&matching, b"dump".to_vec()).await?;
    backups::save(&mismatched, b"dump".to_vec()).await?;

    app.command("backup:list")
        .await
        .assert_successful()
        .assert_output_contains(&matching);

    // Unknown names, path tricks and a backup of the other kind of database are refused.
    for (name, reason) in [
        (format!("backup-29990101-000000-x{mine}"), "no backup named"),
        ("../.env".to_owned(), "no backup named"),
        (mismatched, "another kind of database"),
    ] {
        app.command_args(["backup:restore", name.as_str(), "--force"])
            .await
            .assert_failed()
            .assert_error_output_contains(reason);
    }

    // Without a yes, nothing happens.
    app.command(&format!("backup:restore {matching}"))
        .expects_confirmation(format!("Replace everything in the database with {matching}?"), false)
        .await
        .assert_exit_code(1);
    assert_eq!(backups::list().await?.len(), 2, "no safety copy was made");
    drop(disk);

    Ok(())
}

// --- Startup checks ------------------------------------------------------------------------------

#[laravel::test(app = single_server)]
async fn dep_3_single_server_settings_are_flagged(_app: Application) {
    let warnings = deployment_checks::warnings(&laravel::config()).join("\n");

    for setting in [
        "CACHE_STORE",
        "SESSION_DRIVER",
        "MEDIA_DISK",
        "BACKUP_DISK",
        "APP_DEBUG",
    ] {
        assert!(warnings.contains(setting), "{setting} is flagged in:\n{warnings}");
    }
}

#[laravel::test(app = object_storage)]
async fn dep_3_backups_in_the_public_media_bucket_are_flagged(_app: Application) {
    let warnings = deployment_checks::warnings(&laravel::config()).join("\n");

    assert!(warnings.contains("BACKUP_BUCKET"), "{warnings}");
}

#[laravel::test(app = shared_everything)]
async fn dep_3_buckets_without_s3_support_are_flagged(_app: Application) {
    let error = deployment_checks::s3_unavailable(&laravel::config());

    if cfg!(feature = "s3") {
        assert_eq!(error, None);
    } else {
        let error = error.expect("the media bucket is flagged");
        assert!(error.contains("MEDIA_DISK=s3"), "{error}");
        assert!(error.contains("--features s3"), "{error}");
    }
}

#[laravel::test(app = single_server)]
async fn dep_3_local_disks_need_no_s3_support(_app: Application) {
    assert_eq!(deployment_checks::s3_unavailable(&laravel::config()), None);
}

#[laravel::test(app = shared_everything)]
async fn dep_3_shared_settings_pass(_app: Application) {
    assert_eq!(deployment_checks::warnings(&laravel::config()), Vec::<String>::new());
}

#[test]
fn dep_3_only_processes_that_stay_running_log_the_checks() {
    let stays_running = |line: &str| deployment_checks::stays_running(line.split(' ').map(str::to_owned));

    for line in [
        "app",
        "app serve",
        "app queue:work --tries 3",
        "app schedule:work",
        "app reverb:start",
    ] {
        assert!(stays_running(line), "{line}");
    }
    for line in [
        "app schedule:run --no-interaction",
        "app --no-interaction pages:publish-scheduled",
        "app doctor",
    ] {
        assert!(!stays_running(line), "{line}");
    }
}

// --- Scheduler -----------------------------------------------------------------------------------

#[laravel::test]
async fn dep_4_only_the_admins_server_runs_the_schedule_and_only_when_asked(_app: Application) {
    let runs_here = |role: &str, in_server: bool| {
        let mut config = (*laravel::config()).clone();
        config.section_mut::<Cms>().app_role = role.to_owned();
        config.section_mut::<ScheduleConfig>().in_server = in_server;
        server_schedule::runs_here(&config)
    };

    assert!(runs_here("admin", true));
    assert!(runs_here("all", true));
    assert!(!runs_here("site", true));
    assert!(!runs_here("admin", false));
}

#[test]
fn dep_4_what_a_scheduled_command_prints_is_told_from_its_log_lines() {
    assert!(server_schedule::is_log_line(
        r#"{"level":"error","message":"The disk is full"}"#
    ));

    for printed in ["Backup backup-1.dump created.", "3", "[1]", "{broken"] {
        assert!(!server_schedule::is_log_line(printed), "{printed}");
    }
}

#[test]
fn dep_4_scheduled_tasks_can_be_switched_off() {
    assert_eq!(ScheduleConfig::when("0 3 * * *"), Some("0 3 * * *"));
    assert_eq!(ScheduleConfig::when(" 15 * * * * "), Some("15 * * * *"));
    assert_eq!(ScheduleConfig::when("off"), None);
    assert_eq!(ScheduleConfig::when("OFF"), None);
    assert_eq!(ScheduleConfig::when(""), None);
}
