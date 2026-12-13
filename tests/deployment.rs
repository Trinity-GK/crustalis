use app::config::schedule::ScheduleConfig;
use app::models::{Media, User};
use app::support::{backups, deployment_checks};
use app::testing::sudo;
use laravel::http::client::Attachment;
use laravel::queue;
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
async fn dep_1_uploads_go_to_the_media_disk_and_are_served_from_media_url(app: Application) -> laravel::Result<()> {
    let _queue = queue::fake();
    let bucket = storage::fake("s3")?;
    let editor = User::factory().editor().with_two_factor().create().await?;

    app.post("/admin/media")
        .acting_as(&editor)
        .form([("alt", "A photo")])
        .attach("file", Attachment::fake_image("photo.png", 1600, 900))
        .await
        .assert_redirect();

    let media = Media::first_where(Media::original_name.eq("photo.png")).await?.unwrap();
    assert_eq!(media.disk, "s3");
    bucket.assert_exists(&media.path("original")).await;
    assert_eq!(
        media.urls().large,
        format!("https://cdn.example.com/{}", media.path("large"))
    );

    Ok(())
}

#[laravel::test(app = object_storage)]
async fn dep_1_backups_go_to_the_backup_disk_and_only_the_newest_are_kept(app: Application) -> laravel::Result<()> {
    let bucket = storage::fake("s3")?;
    let admin = User::factory().admin().with_two_factor().create().await?;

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

    app.get("/admin/system/backups/backup-20220101-000000.sqlite")
        .acting_as(&admin)
        .with_session(sudo())
        .await
        .assert_ok()
        .assert_header_contains("content-disposition", "backup-20220101-000000.sqlite");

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
    backups::save("backup-20260101-000000-abc.sqlite", b"dump".to_vec()).await?;
    backups::save("backup-20260101-000000-abc.dump", b"dump".to_vec()).await?;

    app.command("backup:list")
        .await
        .assert_successful()
        .assert_output_contains("backup-20260101-000000-abc.sqlite");

    // Unknown names, path tricks and a PostgreSQL dump on this SQLite database are refused.
    for (name, reason) in [
        ("backup-29990101-000000-x.sqlite", "no backup named"),
        ("../.env", "no backup named"),
        ("backup-20260101-000000-abc.dump", "another kind of database"),
    ] {
        app.command_args(["backup:restore", name, "--force"])
            .await
            .assert_failed()
            .assert_error_output_contains(reason);
    }

    // Without a yes, nothing happens.
    app.command("backup:restore backup-20260101-000000-abc.sqlite")
        .expects_confirmation(
            "Replace everything in the database with backup-20260101-000000-abc.sqlite?",
            false,
        )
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
async fn dep_3_shared_settings_pass(_app: Application) {
    assert_eq!(deployment_checks::warnings(&laravel::config()), Vec::<String>::new());
}

// --- Scheduler -----------------------------------------------------------------------------------

#[test]
fn dep_4_scheduled_tasks_can_be_switched_off() {
    assert_eq!(ScheduleConfig::when("0 3 * * *"), Some("0 3 * * *"));
    assert_eq!(ScheduleConfig::when(" 15 * * * * "), Some("15 * * * *"));
    assert_eq!(ScheduleConfig::when("off"), None);
    assert_eq!(ScheduleConfig::when("OFF"), None);
    assert_eq!(ScheduleConfig::when(""), None);
}
