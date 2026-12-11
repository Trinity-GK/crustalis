//! Showcase mode (`SHOWCASE_MODE=true`): a public demo anyone can sign in to and browse, on fake
//! data, where nothing they do is saved (docs/features/showcase.md).
//!
//! [`prepare`] runs in `main` before anything else. It overrides the settings that could reach
//! real data or the outside world, points the database at a fresh SQLite file in the temp folder,
//! and, for the server, migrates it and fills it with the `showcase` seeder. [`refuse_changes`]
//! then turns away every request that would change something.

use std::path::PathBuf;

use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::config::cms::Cms;
use crate::http::precognition::is_precognitive;

/// What every request that would change something is told.
pub const REFUSED: &str = "This is a showcase: changes are turned off.";

/// Requests that change nothing anyone else sees: signing in and out, the visitor's own language,
/// site and cookie choices, previews and checks, and page locks (which expire on their own). A
/// `{}` matches one path segment; admin paths are matched without their `/admin` prefix.
const ALLOWED: &[(&str, &str)] = &[
    ("POST", "/login"),
    ("POST", "/logout"),
    ("POST", "/confirm-password"),
    ("POST", "/impersonate/stop"),
    ("PUT", "/locale"),
    ("PUT", "/current-site"),
    ("POST", "/consent"),
    ("POST", "/markdown-previews"),
    ("POST", "/content-checks"),
    ("POST", "/pages/{}/lock"),
    ("DELETE", "/pages/{}/lock"),
];

/// Whether this process runs as a showcase.
pub fn is_on() -> bool {
    laravel::config().section::<Cms>().showcase_mode
}

/// What every page knows about the showcase: the demo accounts to sign in with, and their shared
/// password. `None` outside showcase mode, so a real site never sends the demo password.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct Showcase {
    pub password: &'static str,
    pub accounts: Vec<ShowcaseAccount>,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ShowcaseAccount {
    pub email: &'static str,
    /// `admin`, `editor` or `writer`, which the sign-in page names.
    pub role: &'static str,
}

pub fn shared() -> Option<Showcase> {
    is_on().then(|| Showcase {
        password: crate::seeders::DEMO_PASSWORD,
        accounts: [
            ("demo-admin@example.test", "admin"),
            ("demo-editor@example.test", "editor"),
            ("demo-writer@example.test", "writer"),
        ]
        .into_iter()
        .map(|(email, role)| ShowcaseAccount { email, role })
        .collect(),
    })
}

/// Run first in `main`. With `SHOWCASE_MODE` on (in the environment or `.env`), forces the safe
/// settings and, when the process is about to serve, makes and fills a fresh database. Does
/// nothing otherwise.
pub fn prepare() -> Result<(), String> {
    if !requested() {
        return Ok(());
    }
    let database = database_path();
    let url = format!(
        "sqlite://{}?mode=rwc",
        database.display().to_string().replace('\\', "/")
    );
    let forced = [
        ("SHOWCASE_MODE", "true"),
        ("APP_ROLE", "all"),
        ("DB_CONNECTION", "sqlite"),
        ("DATABASE_URL", url.as_str()),
        ("QUEUE_CONNECTION", "sync"),
        ("CACHE_STORE", "database"),
        ("SESSION_DRIVER", "database"),
        ("BROADCAST_CONNECTION", "log"),
        ("MAIL_MAILER", "log"),
        ("SEARCH_ENGINE", "database"),
        ("MEDIA_DISK", "public"),
        ("REGISTRATION_ENABLED", "false"),
        ("REQUIRE_STAFF_2FA", "false"),
        ("PASSWORD_BREACH_CHECK", "false"),
        ("TURNSTILE_SITE_KEY", ""),
        ("TURNSTILE_SECRET_KEY", ""),
        ("SENTRY_DSN", ""),
    ];
    for (name, value) in forced {
        // SAFETY: called first in `main`; nothing else runs yet, and the async runtime and its
        // threads start later, inside `run`.
        unsafe { std::env::set_var(name, value) };
    }

    if serving() {
        for suffix in ["", "-wal", "-shm"] {
            let file = PathBuf::from(format!("{}{suffix}", database.display()));
            if file.exists() {
                std::fs::remove_file(&file).map_err(|error| format!("{}: {error}", file.display()))?;
            }
        }
        run_self(&["migrate", "--force"])?;
        // `--force`: an image runs with APP_ENV=production, where seeding asks for confirmation.
        run_self(&["db:seed", "showcase", "--force"])?;
        eprintln!(
            "Showcase mode: fake data in {}, and changes are refused.",
            database.display()
        );
    }
    Ok(())
}

/// Added only in showcase mode. Turns away every request that would change something, except those in [`ALLOWED`] and
/// Precognition's validation-only requests. An Inertia form goes back with the notice as a toast;
/// anything else gets a `403`.
#[middleware]
pub async fn refuse_changes(request: Request, next: Next) -> laravel::Result<Response> {
    let method = request.method().as_str().to_owned();
    if matches!(method.as_str(), "GET" | "HEAD" | "OPTIONS")
        || is_precognitive(&request)
        || allowed(&method, request.path())
    {
        return Ok(next.run(request).await);
    }
    if request.header("x-inertia").is_some() {
        // 303, so the browser goes back with a GET whatever the refused method was.
        return Ok(Redirect::back()
            .status(StatusCode::SEE_OTHER)
            .with("status", REFUSED)
            .into_response());
    }
    Ok(Json(serde_json::json!({ "message": REFUSED }))
        .into_response()
        .with_status(StatusCode::FORBIDDEN))
}

fn allowed(method: &str, path: &str) -> bool {
    let path = path
        .strip_prefix("/admin")
        .filter(|rest| rest.starts_with('/'))
        .unwrap_or(path);
    let path = path.trim_end_matches('/');
    ALLOWED.iter().any(|(allowed_method, pattern)| {
        *allowed_method == method && {
            let (pattern, path): (Vec<&str>, Vec<&str>) = (pattern.split('/').collect(), path.split('/').collect());
            pattern.len() == path.len()
                && pattern
                    .iter()
                    .zip(&path)
                    .all(|(want, got)| *want == "{}" && !got.is_empty() || want == got)
        }
    })
}

fn requested() -> bool {
    let truthy = |value: &str| {
        matches!(
            value.trim().trim_matches('"').to_ascii_lowercase().as_str(),
            "true" | "1" | "yes" | "on"
        )
    };
    match std::env::var("SHOWCASE_MODE") {
        Ok(value) => truthy(&value),
        Err(_) => std::fs::read_to_string(".env").is_ok_and(|env| {
            env.lines()
                .filter_map(|line| line.trim().strip_prefix("SHOWCASE_MODE="))
                .next_back()
                .is_some_and(truthy)
        }),
    }
}

/// A file of its own in the temp folder, so a showcase never shares a database with anything.
fn database_path() -> PathBuf {
    std::env::temp_dir().join("crustalis-showcase.sqlite")
}

/// Whether this process will serve requests, which is what the binary does without a command.
fn serving() -> bool {
    let command = std::env::args().skip(1).find(|argument| !argument.starts_with('-'));
    command.is_none_or(|command| command == "serve")
}

fn run_self(arguments: &[&str]) -> Result<(), String> {
    let binary = std::env::current_exe().map_err(|error| error.to_string())?;
    let status = std::process::Command::new(binary)
        .args(arguments)
        .status()
        .map_err(|error| error.to_string())?;
    match status.success() {
        true => Ok(()),
        false => Err(format!(
            "`{}` failed while preparing the showcase.",
            arguments.join(" ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::allowed;

    #[test]
    fn showcase_1_only_session_preview_and_lock_requests_pass() {
        assert!(allowed("POST", "/login"));
        assert!(allowed("POST", "/admin/pages/12/lock"));
        assert!(allowed("DELETE", "/admin/pages/12/lock/"));
        assert!(allowed("PUT", "/locale"));
        assert!(!allowed("PUT", "/admin/pages/12"));
        assert!(!allowed("POST", "/admin/pages//lock"));
        assert!(!allowed("DELETE", "/admin/pages/12"));
        assert!(!allowed("GET", "/login"));
        assert!(!allowed("POST", "/administrator/login"));
    }
}
