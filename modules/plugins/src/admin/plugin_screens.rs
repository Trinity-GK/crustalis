//! `/admin/plugins/{id}/screens/…`: the admin screens a plugin's code describes as JSON, for staff
//! who hold the screen's permission while the plugin is on for the site. A `GET` draws the screen
//! (admin/plugins/Screen.vue); a `POST` from its form or buttons redirects or says what's invalid.

use laravel::http::Method;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use cms_kernel::models::{Permission, User};

use crate::registry::{self, Active};
use crate::runtime::{self, types};
use crate::screen;

/// `GET /admin/plugins/{id}/screens`.
pub async fn index(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    draw(&user, &request).await
}

/// `GET /admin/plugins/{id}/screens/…`.
pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Page> {
    draw(&user, &request).await
}

/// `POST /admin/plugins/{id}/screens/…`: a form or button.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let (active, path) = find(&user, &request).await?;
    let answer = ask(&active, &user, &request, &path).await?;
    let base = format!("/admin/plugins/{}/screens", active.plugin.manifest.id);
    match answer {
        types::AdminAnswer::Redirect(to) => {
            screen::path(&to.path).map_err(|_| unavailable())?;
            if let Some(message) = to.message {
                inertia::flash("toast", message.chars().take(200).collect::<String>())?;
            }
            Ok(Redirect::to(format!("{base}{}", to.path)))
        }
        types::AdminAnswer::Invalid(fields) => {
            let mut errors = InvalidInput::new();
            for (key, message) in fields.into_iter().take(40) {
                errors.add(key, message.chars().take(300).collect::<String>());
            }
            Err(errors.into())
        }
        types::AdminAnswer::Screen(_) => Ok(Redirect::back()),
    }
}

async fn draw(user: &User, request: &Request) -> laravel::Result<Page> {
    let (active, path) = find(user, request).await?;
    let types::AdminAnswer::Screen(json) = ask(&active, user, request, &path).await? else {
        return Err(unavailable());
    };
    let drawn = screen::read(&json, true).map_err(|error| {
        tracing::warn!(plugin = active.plugin.manifest.id, %error, "plugin sent a screen the admin can't draw");
        unavailable()
    })?;
    let manifest = &active.plugin.manifest;

    Ok(inertia::render(
        "admin/plugins/Screen",
        props! {
            "plugin" => json!({ "key": manifest.id, "name": manifest.name }),
            "base" => format!("/admin/plugins/{}/screens", manifest.id),
            "path" => path,
            "screen" => drawn,
        },
    ))
}

/// The plugin named in the path, if it's on here and has a screen there this person may open,
/// and the path after `/screens`.
async fn find(user: &User, request: &Request) -> laravel::Result<(Active, String)> {
    let rest = request.path().strip_prefix("/admin/plugins/").unwrap_or_default();
    let (key, path) = rest.split_once("/screens").unwrap_or((rest, ""));
    // Permissions are matched on the path as written, so only plain ones get that far: `..`, `//`
    // or `%2F` could reach a guarded screen through an open one.
    crate::screen::path(path).map_err(|_| laravel::abort(404))?;
    let active = registry::here()
        .into_iter()
        .find(|active| active.plugin.manifest.id == key && active.plugin.code.is_some())
        .ok_or_else(|| laravel::abort(404))?;
    let screens = active
        .plugin
        .manifest
        .code
        .as_ref()
        .map(|code| code.screens.clone())
        .unwrap_or_default();
    let declared = screens
        .iter()
        .filter(|screen| path == screen.path || path.starts_with(&format!("{}/", screen.path)))
        .max_by_key(|screen| screen.path.len())
        .ok_or_else(|| laravel::abort(404))?;
    if let Some(key) = &declared.permission {
        let allowed = match Permission::from_key(key) {
            Some(permission) => user.can_do(permission).await?,
            None => false,
        };
        laravel::abort_unless(allowed, 403)?;
    }
    Ok((active, path.to_owned()))
}

async fn ask(active: &Active, user: &User, request: &Request, path: &str) -> laravel::Result<types::AdminAnswer> {
    let code = active.plugin.code.as_ref().ok_or_else(|| laravel::abort(404))?;
    let method = request.method();
    let incoming = types::Request {
        method: method.as_str().to_owned(),
        path: if path.is_empty() { "/".into() } else { path.to_owned() },
        query: request.uri().query().unwrap_or_default().to_owned(),
        headers: Vec::new(),
        body: match *method {
            Method::GET | Method::HEAD => Vec::new(),
            _ => request.content().map(|body| body.to_vec()).unwrap_or_default(),
        },
    };
    code.admin_screen(&active.caller, runtime::user(user), incoming)
        .await
        .ok_or_else(unavailable)
}

fn unavailable() -> laravel::Error {
    laravel::abort_with(503, "The plugin couldn't answer.")
}
