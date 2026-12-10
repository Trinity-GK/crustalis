//! Which site a request is for (docs/multi-site.md), and the checks that keep each site's data to
//! itself. The site lives in the request's context, so queued jobs dispatched by the request run on
//! the same site.

use laravel::db;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use laravel::auth::Auth;

use crate::models::{DEFAULT_SITE, Site, User};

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

/// Whether new uploads on the current site are shared with every site (`sites.shared_media`).
pub async fn shares_media() -> laravel::Result<bool> {
    Ok(Site::find(current_id()).await?.is_none_or(|site| site.shared_media))
}

/// Refuses a write to a file or folder another site owns; shared ones (`None`) any site may change.
pub fn ensure_library_writable(site_id: Option<u64>) -> laravel::Result<()> {
    site_id.map_or(Ok(()), ensure_writable)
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

/// The sites `user` may open the admin on, in order.
pub async fn staff_sites(user: &User) -> laravel::Result<Vec<Site>> {
    let mut theirs = Vec::new();
    for site in Site::query().order_by(Site::id.asc()).get().await? {
        if user.is_staff_on(site.id).await? {
            theirs.push(site);
        }
    }

    Ok(theirs)
}

/// The site the admin works on: the one chosen with the switcher, while it exists and the person
/// still works on it; otherwise the first site they work on, or the default site.
async fn chosen_in(session: &Session, auth: &Auth<User>) -> laravel::Result<u64> {
    let chosen = match session.get::<u64>(ADMIN_SITE) {
        Some(id) => Site::find(id).await?.map(|site| site.id),
        None => None,
    };
    let Some(user) = auth.user().await? else {
        return Ok(chosen.unwrap_or(DEFAULT_SITE));
    };

    let site = chosen.unwrap_or(DEFAULT_SITE);
    if user.is_staff_on(site).await? {
        return Ok(site);
    }

    Ok(staff_sites(&user).await?.first().map_or(site, |first| first.id))
}

/// The admin panel (and its realtime channels) work on the site chosen in the session; everything
/// else on the site whose host the request came to.
fn is_admin_path(path: &str) -> bool {
    path == "/admin" || path.starts_with("/admin/") || path.starts_with("/broadcasting/")
}

#[middleware]
pub async fn resolve_site(
    session: Session,
    auth: Auth<User>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let site = match is_admin_path(request.path()) {
        // Boxed: this runs around every admin request, and its state would otherwise sit on the stack.
        true => Box::pin(chosen_in(&session, &auth)).await?,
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
