//! `doctor`: checks that this installation can run, like `cargo loco doctor`. Run it after
//! deploying or when something misbehaves; it exits with status 1 when a check fails, so it also
//! works as a release step.

use std::time::Duration;

use laravel::cache;
use laravel::config::database::Source;
use laravel::console::{Console, command};
use laravel::db;
use laravel::storage;
use laravel::time::ToSpan;

use crate::config::cms::Cms;
use crate::modules::{Level, ModuleCheck};
use crate::support::{deployment_checks, queue_info, realtime};

enum Outcome {
    Ok(String),
    Warn(String),
    Fail(String),
}

/// Check that the database, cache, queue, storage, WebSocket server and built assets work.
#[command("doctor")]
pub async fn doctor(console: &mut Console) -> laravel::Result<u8> {
    let checks = [
        ("Database", database().await),
        ("Cache", cache_store().await),
        ("Queue", queue().await),
        ("Media storage", media_storage().await),
        ("WebSockets", websockets().await),
        ("Frontend build", frontend_build()),
        ("Server-side rendering", server_rendering().await),
        ("Backups", backups().await),
    ];

    let config = laravel::config();
    let modules = deployment_checks::module_checks(&config);
    let module_checks = modules.iter().map(module_outcome);

    let mut failed = 0;
    for (name, outcome) in checks
        .into_iter()
        .map(|(name, outcome)| (name.to_owned(), outcome))
        .chain(module_checks)
    {
        match outcome {
            Outcome::Ok(detail) => console.line(format!("  ✓ {name}: {detail}")),
            Outcome::Warn(detail) => console.line(format!("  ⚠ {name}: {detail}")),
            Outcome::Fail(detail) => {
                failed += 1;
                console.line(format!("  ✗ {name}: {detail}"));
            }
        }
    }

    // Settings that only work on one server, which matter in production (logged at startup too).
    let warnings = match config.app.env.is_production() {
        true => {
            let mut warnings = deployment_checks::warnings(&config);
            warnings.extend(deployment_checks::offsite_warning().await);
            warnings
        }
        false => Vec::new(),
    };
    for warning in warnings {
        console.line(format!("  ⚠ {warning}"));
    }

    console.new_line();
    if failed == 0 {
        console.success("Everything this installation needs is working.");
        Ok(0)
    } else {
        console.error(format!("{failed} check(s) failed."));
        Ok(1)
    }
}

/// A module's check as a line of its own; an error fails `doctor` like a core one.
fn module_outcome(check: &ModuleCheck) -> (String, Outcome) {
    let outcome = match check.level {
        Level::Note => Outcome::Ok(check.message.clone()),
        Level::Warning => Outcome::Warn(check.message.clone()),
        Level::Error => Outcome::Fail(check.message.clone()),
    };
    (format!("Module {}", check.module), outcome)
}

async fn database() -> Outcome {
    match db::table("migrations").count().await {
        Ok(count) => Outcome::Ok(format!("connected, {count} migrations run")),
        Err(error) => Outcome::Fail(format!("{error} (is DATABASE_URL right, and has `migrate` run?)")),
    }
}

async fn cache_store() -> Outcome {
    let store = laravel::config()
        .section::<laravel::config::cache::Cache>()
        .default
        .clone();
    let key = format!("doctor:{}", laravel::str::random(8));

    let result = async {
        cache::put(&key, "ok", 10.seconds()).await?;
        cache::pull::<String>(&key).await
    }
    .await;

    match result {
        Ok(Some(value)) if value == "ok" => Outcome::Ok(format!("{store} store reads and writes")),
        Ok(_) => Outcome::Fail(format!("the {store} store didn't return what was written")),
        Err(error) => Outcome::Fail(format!("{store}: {error}")),
    }
}

async fn queue() -> Outcome {
    let failed = match queue_info::failed().await {
        Ok(failed) => failed,
        Err(error) => return Outcome::Fail(error.to_string()),
    };

    match failed {
        0 => Outcome::Ok("no failed jobs (make sure a `queue:work` process runs)".to_owned()),
        n => Outcome::Warn(format!("{n} failed job(s): see /admin/system")),
    }
}

async fn media_storage() -> Outcome {
    let name = laravel::config().section::<Cms>().media_disk.clone();
    let path = format!(".doctor-{}", laravel::str::random(8));

    let result = async {
        let disk = storage::disk(&name)?;
        disk.put(&path, "ok").await?;
        disk.delete(&path).await
    }
    .await;

    match result {
        Ok(()) => Outcome::Ok(format!("the {name} disk is writable")),
        Err(error) => Outcome::Fail(format!("{name}: {error}")),
    }
}

async fn websockets() -> Outcome {
    let Some(client) = realtime::client() else {
        return Outcome::Ok("off (BROADCAST_CONNECTION isn't reverb); pages work without live updates".to_owned());
    };

    match reachable(&client.host, client.port).await {
        true => Outcome::Ok(format!("{} answers", client.websocket_origin())),
        false => Outcome::Fail(format!(
            "nothing answers at {} (start `reverb:start`, or check REVERB_PUBLIC_URL)",
            client.websocket_origin()
        )),
    }
}

fn frontend_build() -> Outcome {
    let app = &laravel::config().app;

    if app.public_path("hot").exists() {
        return Outcome::Ok("Vite's dev server is running".to_owned());
    }

    match app.public_path("build/manifest.json").exists() {
        true if app.public_path("build/fonts-manifest.json").exists() => Outcome::Ok("built, with fonts".to_owned()),
        true => Outcome::Warn("built, but without fonts: pages use system fonts".to_owned()),
        false => Outcome::Fail("public/build is missing: run `npm run build`".to_owned()),
    }
}

async fn server_rendering() -> Outcome {
    let config = laravel::config();
    if !config.section::<laravel::config::inertia::Inertia>().ssr {
        return Outcome::Ok("off (INERTIA_SSR); pages render in the browser".to_owned());
    }

    if let Some(url) = &config.section::<Cms>().ssr_url {
        let address = url.trim_start_matches("http://").trim_start_matches("https://");
        let (host, port) = address.split_once(':').unwrap_or((address, "80"));
        let port: u16 = port.trim_end_matches('/').parse().unwrap_or(80);

        return match reachable(host, port).await {
            true => Outcome::Ok(format!("the SSR server at {url} answers")),
            false => Outcome::Fail(format!(
                "nothing answers at SSR_URL ({url}); pages fall back to the browser"
            )),
        };
    }

    match config.app.base_path.join("bootstrap/ssr/ssr.js").exists() {
        true => Outcome::Ok("bootstrap/ssr/ssr.js is built".to_owned()),
        false => Outcome::Fail("bootstrap/ssr/ssr.js is missing: run `npm run build:ssr`".to_owned()),
    }
}

async fn backups() -> Outcome {
    let config = laravel::config();
    let database = config.section::<laravel::config::database::Database>();
    let on_postgres = database
        .connections
        .get(&database.default)
        .is_some_and(|connection| matches!(&connection.source, Source::Url(url) if url.starts_with("postgres")));

    if !on_postgres {
        return Outcome::Ok("SQLite backups need nothing extra".to_owned());
    }

    match laravel::process::run(["pg_dump", "--version"]).await {
        Ok(output) if output.successful() => Outcome::Ok(output.output().trim().to_owned()),
        _ => Outcome::Fail("pg_dump isn't installed: backups of PostgreSQL need it".to_owned()),
    }
}

async fn reachable(host: &str, port: u16) -> bool {
    let connect = tokio::net::TcpStream::connect((host.trim_matches(['[', ']']), port));

    matches!(tokio::time::timeout(Duration::from_secs(3), connect).await, Ok(Ok(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doctor_1_a_module_error_fails_like_a_core_one() {
        let check = ModuleCheck {
            module: "reviews",
            level: Level::Error,
            message: "REVIEWS_API_KEY is empty".to_owned(),
        };

        let (name, outcome) = module_outcome(&check);
        assert_eq!(name, "Module reviews");
        assert!(matches!(outcome, Outcome::Fail(message) if message == "REVIEWS_API_KEY is empty"));
    }
}
