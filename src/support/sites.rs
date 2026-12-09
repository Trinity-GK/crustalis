//! Which site a request is for (docs/multi-site.md), and the checks that keep each site's data to
//! itself. The site lives in the request's context, so queued jobs dispatched by the request run on
//! the same site.

use laravel::db;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use crate::models::{DEFAULT_SITE, Site};

const CONTEXT_KEY: &str = "site_id";

/// The session key holding the site the admin works on.
pub const ADMIN_SITE: &str = "admin_site";

/// Route parameters that name a row of a per-site table. A request naming another site's row is
/// answered as if the row didn't exist, before any handler sees it.
const SCOPED_PARAMETERS: [(&str, &str); 2] = [("page", "pages"), ("menu_item", "menu_items")];

/// The current request's site, or the default site outside a request.
pub fn current_id() -> u64 {
    laravel::context::get::<u64>(CONTEXT_KEY).unwrap_or(DEFAULT_SITE)
}

/// Whether a row stamped with `site_id` belongs to the current site.
pub fn is_current(site_id: u64) -> bool {
    site_id == current_id()
}

/// Refuses a write to a row of another site. Only requests (and the jobs they dispatch) pick a
/// site; console commands may maintain every site's rows.
pub fn ensure_writable(site_id: u64) -> laravel::Result<()> {
    match laravel::context::get::<u64>(CONTEXT_KEY) {
        Some(current) if current != site_id => Err(laravel::abort(404)),
        _ => Ok(()),
    }
}

/// Runs the rest of the request on `site`.
pub fn enter(site: u64) {
    laravel::context::add(CONTEXT_KEY, site);
}

/// The site answering on `host`: the one listing it, or the default site.
pub async fn for_host(host: &str) -> laravel::Result<u64> {
    let host = host.split(':').next().unwrap_or_default();
    let sites = Site::all().await?;

    Ok(sites
        .iter()
        .find(|site| site.answers_on(host))
        .map_or(DEFAULT_SITE, |site| site.id))
}

/// The site an admin chose with the switcher, if it still exists.
async fn chosen_in(session: &Session) -> laravel::Result<u64> {
    let Some(id) = session.get::<u64>(ADMIN_SITE) else {
        return Ok(DEFAULT_SITE);
    };

    Ok(match Site::find(id).await? {
        Some(site) => site.id,
        None => DEFAULT_SITE,
    })
}

/// The admin panel (and its realtime channels) work on the site chosen in the session; everything
/// else on the site whose host the request came to.
fn is_admin_path(path: &str) -> bool {
    path == "/admin" || path.starts_with("/admin/") || path.starts_with("/broadcasting/")
}

#[middleware]
pub async fn resolve_site(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    let site = match is_admin_path(request.path()) {
        true => chosen_in(&session).await?,
        false => for_host(&request.host()).await?,
    };

    enter(site);
    refuse_other_sites_rows(&request).await?;

    Ok(next.run(request).await)
}

/// The API has no session: it always serves the site of its host.
#[middleware]
pub async fn resolve_api_site(request: Request, next: Next) -> laravel::Result<Response> {
    enter(for_host(&request.host()).await?);
    refuse_other_sites_rows(&request).await?;

    Ok(next.run(request).await)
}

async fn refuse_other_sites_rows(request: &Request) -> laravel::Result<()> {
    for (parameter, table) in SCOPED_PARAMETERS {
        let Some(id) = request.route(parameter).and_then(|id| id.parse::<i64>().ok()) else {
            continue;
        };

        let owner: Option<i64> = db::table(table).filter(db::col("id").eq(id)).value("site_id").await?;
        if owner.is_some_and(|owner| owner as u64 != current_id()) {
            return Err(laravel::abort(404));
        }
    }

    Ok(())
}
