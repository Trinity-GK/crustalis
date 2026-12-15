//! Which site a request is for (docs/multi-site.md), and the checks that keep each site's data to
//! itself. The site lives in the request's context, so queued jobs dispatched by the request run on
//! the same site.

use laravel::db;
use laravel::http::{Next, middleware};
use laravel::prelude::*;

use laravel::auth::Auth;

use crate::models::{DEFAULT_SITE, Site, User};

const CONTEXT_KEY: &str = "site_id";

/// The entered site's id and address, so code without a query at hand (`seo::site_base`) builds
/// its absolute links on that site and not on the default one.
const ADDRESS_KEY: &str = "site_address";
/// The entered site's name, as it shows visitors.
const NAME_KEY: &str = "site_title";
/// Every site's address but the default one's, for commands that loop over [`ids`].
const ADDRESSES_KEY: &str = "site_addresses";

/// Tells the security headers, which wrap the web middleware and so don't see the site it enters,
/// which site the request was for: they put an empty one on the request, [`resolve_site`] fills it.
#[derive(Clone, Default)]
pub struct ResolvedSite(std::sync::Arc<std::sync::atomic::AtomicU64>);

impl ResolvedSite {
    /// The site the request was for, if the web middleware resolved one.
    pub fn get(&self) -> Option<u64> {
        Some(self.0.load(std::sync::atomic::Ordering::Acquire)).filter(|site| *site != 0)
    }

    fn set(&self, site: u64) {
        self.0.store(site, std::sync::atomic::Ordering::Release);
    }
}

/// The session key holding the site the admin works on.
pub const ADMIN_SITE: &str = "admin_site";

/// A route parameter naming a row of a per-site table: one with its own `site_id`, or one that
/// belongs to a page (`page_id`) and so to the page's site, for the pages module and those that
/// require it.
#[derive(Debug, Clone, Copy)]
pub enum Scoped {
    Site(&'static str, &'static str),
    Page(&'static str, &'static str),
}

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

/// Enters `site` along with its languages (see `i18n::locales`), as requests do.
async fn enter_with_languages(site: u64) -> laravel::Result<()> {
    enter(site);
    if let Some(site) = Site::find(site).await? {
        if let Some(address) = address_of(&site).filter(|_| site.id != DEFAULT_SITE) {
            laravel::context::add_hidden(ADDRESS_KEY, (site.id, address));
        }
        laravel::context::add_hidden(crate::support::i18n::SITE_LANGUAGES, site.languages());
    }
    let name = crate::support::settings::current().await?.site_name.clone();
    laravel::context::add_hidden(NAME_KEY, (site, name));

    Ok(())
}

/// Every site's id, in order. Commands and scheduled tasks start on no site (and so see only the
/// default site's rows through `on_site()`): what they do per site loops over these, `enter`s each
/// and `leave`s at the end.
pub async fn ids() -> laravel::Result<Vec<u64>> {
    let sites = Site::query().order_by(Site::id.asc()).get().await?;
    let addresses: std::collections::BTreeMap<u64, String> = sites
        .iter()
        .filter(|site| site.id != DEFAULT_SITE)
        .filter_map(|site| Some((site.id, address_of(site)?)))
        .collect();
    laravel::context::add_hidden(ADDRESSES_KEY, addresses);
    let ids: Vec<u64> = sites.iter().map(|site| site.id).collect();

    Ok(if ids.is_empty() { vec![DEFAULT_SITE] } else { ids })
}

/// Back to no site, after a command has `enter`ed each one.
pub fn leave() {
    laravel::context::forget(CONTEXT_KEY);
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

/// Whether `host` is one of this installation's own: `APP_URL`'s, `SITE_URL`'s, `ADMIN_URL`'s, or a
/// site's. Outside local development and tests, requests for any other host are refused (`resolve_site`): links built
/// from the request (sign-in, reset and confirmation links among them) take its host, and a forged
/// `Host` header would otherwise point them at another domain. `APP_HOSTS` adds more. Health checks are exempt, since load
/// balancers send them to an internal address.
pub async fn is_own_host(host: &str) -> laravel::Result<bool> {
    let host = host.split(':').next().unwrap_or_default().trim_end_matches('.');
    let config = laravel::config();
    let cms = config.section::<crate::config::cms::Cms>();
    let configured = [
        Some(config.app.url.to_string()),
        cms.site_url.clone(),
        cms.admin_url.clone(),
    ];
    if configured
        .iter()
        .flatten()
        .filter_map(|url| url::Url::parse(url).ok())
        .any(|url| url.host_str().is_some_and(|own| own.eq_ignore_ascii_case(host)))
        || cms.app_hosts.iter().any(|own| own.trim().eq_ignore_ascii_case(host))
    {
        return Ok(true);
    }
    Ok(Site::all().await?.iter().any(|site| site.answers_on(host)))
}

async fn refuse_other_hosts(request: &Request) -> laravel::Result<()> {
    let env = &laravel::config().app.env;
    if env.is_local()
        || *env == laravel::config::app::Environment::Testing
        || matches!(request.path(), "/up" | "/health")
    {
        return Ok(());
    }
    laravel::abort_unless(Box::pin(is_own_host(&request.host())).await?, 400)
}

/// Where a site's links in emails and other messages point: `SITE_URL` for the default site, and
/// another site's first host name on the same scheme.
pub async fn url_of(site_id: u64) -> laravel::Result<String> {
    if site_id == DEFAULT_SITE {
        return Ok(default_address());
    }
    let site = Site::find(site_id).await?;

    Ok(site.and_then(|site| address_of(&site)).unwrap_or_else(default_address))
}

/// The address of `site_id` when it's a site other than the default one that the request (or the
/// job it dispatched) entered, or that a command listed with [`ids`]; `None` otherwise, for the
/// default site's `SITE_URL`.
/// The current site's name as it shows visitors (Admin → Settings → General), when the request
/// entered it; else `None`.
pub fn known_name() -> Option<String> {
    laravel::context::get_hidden::<(u64, String)>(NAME_KEY)
        .filter(|(site, name)| *site == current_id() && !name.trim().is_empty())
        .map(|(_, name)| name)
}

pub fn known_address(site_id: u64) -> Option<String> {
    if site_id == DEFAULT_SITE {
        return None;
    }
    let entered = laravel::context::get_hidden::<(u64, String)>(ADDRESS_KEY)
        .filter(|(entered, _)| *entered == site_id)
        .map(|(_, address)| address);
    entered.or_else(|| {
        laravel::context::get_hidden::<std::collections::BTreeMap<u64, String>>(ADDRESSES_KEY)?.remove(&site_id)
    })
}

/// A site's first host name, on `SITE_URL`'s scheme.
fn address_of(site: &Site) -> Option<String> {
    let host = site.host_names().into_iter().next()?;
    let scheme = match default_address().starts_with("http://") {
        true => "http",
        false => "https",
    };

    Some(format!("{scheme}://{host}"))
}

/// The default site's address: `SITE_URL`, else `APP_URL` (one process serving both).
fn default_address() -> String {
    crate::support::seo::site_base_in(&laravel::config())
}

/// `url` (from `route!`) on this installation's own address, for links sent by email: the admin's
/// (`ADMIN_URL`) when the admin made it, else the current site's. `route!` takes the host from the
/// request, which the sender controls: a forged `Host` header would otherwise mail someone a sign-in
/// or reset link to another domain.
pub async fn emailed(url: &str) -> laravel::Result<String> {
    let parsed = url::Url::parse(url).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let base = match admin_base(&parsed) {
        Some(base) => base,
        None => match url_of(current_id()).await? {
            base if base.is_empty() => crate::support::seo::site_base(),
            base => base,
        },
    };
    let query = parsed.query().map(|query| format!("?{query}")).unwrap_or_default();

    Ok(format!("{base}{}{query}", parsed.path()))
}

/// A link into the admin for staff to follow from an email, a browser notification or a chat
/// message: `path` on `ADMIN_URL` (else `APP_URL`, one process serving both). On an installation
/// with more than one site it names the current site (`?site=`), so the admin opens on the site the
/// link is about rather than the one its reader last worked on, where the row would be a 404.
pub async fn admin_link(path: &str) -> laravel::Result<String> {
    let config = laravel::config();
    let base = config
        .section::<crate::config::cms::Cms>()
        .admin_url
        .clone()
        .filter(|url| !url.trim().is_empty())
        .unwrap_or_else(|| config.app.url.to_string());

    Ok(format!("{}{}", base.trim_end_matches('/'), on_this_site(path).await?))
}

/// An admin `path` naming the current site (`?site=`) when there is more than one site; others as
/// they are.
pub async fn on_this_site(path: &str) -> laravel::Result<String> {
    if !is_admin_path(path.split(['?', '#']).next().unwrap_or_default()) || Site::query().count().await? < 2 {
        return Ok(path.to_owned());
    }
    let (path, fragment) = path
        .split_once('#')
        .map_or((path, None), |(path, fragment)| (path, Some(fragment)));
    let joiner = if path.contains('?') { '&' } else { '?' };
    let fragment = fragment.map(|fragment| format!("#{fragment}")).unwrap_or_default();

    Ok(format!("{path}{joiner}site={}{fragment}", current_id()))
}

/// `ADMIN_URL`, when the link was made in the admin: always on an admin-only process, and on one that
/// serves both when the request came in on the admin's host. Only the configured address is ever
/// used, so the request's host can choose the admin but never name another domain.
fn admin_base(url: &url::Url) -> Option<String> {
    let config = laravel::config();
    let cms = config.section::<crate::config::cms::Cms>();
    let admin = cms.admin_url.clone()?.trim_end_matches('/').to_owned();
    if admin.is_empty() {
        return None;
    }
    let on_admin_host =
        url::Url::parse(&admin).is_ok_and(|own| own.host_str() == url.host_str() && own.port() == url.port());

    (cms.role() == crate::config::cms::AppRole::Admin || on_admin_host).then_some(admin)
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
async fn chosen_in(session: &Session, auth: &Auth<User>, linked: Option<u64>) -> laravel::Result<u64> {
    // A link from a notice names the site it is about: the admin moves there for someone who works
    // on it, as the switcher would.
    if let (Some(site), Some(user)) = (linked, auth.user().await?)
        && Site::find(site).await?.is_some()
        && user.is_staff_on(site).await?
    {
        session.put(ADMIN_SITE, site);
        return Ok(site);
    }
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

/// The site an admin page's address names (`?site=`, from [`admin_link`]), on a page visit only.
fn linked_site(request: &Request) -> Option<u64> {
    if request.method().as_str() != "GET" {
        return None;
    }
    request
        .uri()
        .query()?
        .split('&')
        .find_map(|pair| pair.strip_prefix("site="))
        .and_then(|site| site.parse().ok())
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
    mut request: Request,
    next: Next,
) -> laravel::Result<Response> {
    refuse_other_hosts(&request).await?;
    let site = match is_admin_path(request.path()) {
        // Boxed: this runs around every admin request, and its state would otherwise sit on the stack.
        true => Box::pin(chosen_in(&session, &auth, linked_site(&request))).await?,
        false => for_host(&request.host()).await?,
    };

    Box::pin(enter_with_languages(site)).await?;
    if let Some(resolved) = request.extensions_mut().get::<ResolvedSite>() {
        resolved.set(site);
    }
    refuse_other_sites_rows(&request).await?;

    Ok(next.run(request).await)
}

/// The API has no session: it always serves the site of its host.
#[middleware]
pub async fn resolve_api_site(request: Request, next: Next) -> laravel::Result<Response> {
    refuse_other_hosts(&request).await?;
    enter_with_languages(for_host(&request.host()).await?).await?;
    refuse_other_sites_rows(&request).await?;

    Ok(next.run(request).await)
}

async fn refuse_other_sites_rows(request: &Request) -> laravel::Result<()> {
    // Each module names its per-site route parameters (`Module::site_scoped`). A request naming
    // another site's row is answered as if the row didn't exist, before any handler sees it.
    let modules = crate::modules::enabled(&laravel::config());
    let scoped = modules.iter().flat_map(|module| module.site_scoped());

    for scope in scoped {
        let (Scoped::Site(parameter, _) | Scoped::Page(parameter, _)) = *scope;
        let Some(id) = request.route(parameter).and_then(|id| id.parse::<i64>().ok()) else {
            continue;
        };
        if site_of(*scope, id).await?.is_some_and(|owner| owner != current_id()) {
            return Err(laravel::abort(404));
        }
    }

    Ok(())
}

/// The site the row `id` named through `scope` belongs to, if it exists.
async fn site_of(scope: Scoped, id: i64) -> laravel::Result<Option<u64>> {
    let owner: Option<i64> = match scope {
        Scoped::Site(_, table) => db::table(table).filter(db::col("id").eq(id)).value("site_id").await?,
        Scoped::Page(_, table) => {
            let page: Option<i64> = db::table(table).filter(db::col("id").eq(id)).value("page_id").await?;
            match page {
                Some(page) => {
                    db::table("pages")
                        .filter(db::col("id").eq(page))
                        .value("site_id")
                        .await?
                }
                None => None,
            }
        }
    };

    Ok(owner.map(|owner| owner as u64))
}

/// Makes a model with a `#[default] site_id: u64` column belong to a site, as pages do: rows are
/// stamped with the current site when created, another site's rows can't be changed or deleted, and
/// `on_site()` starts a query at the current site's rows. The model needs `#[model(hooks)]`.
#[macro_export]
macro_rules! site_owned {
    ($model:ident) => {
        impl ::laravel::model::Hooks for $model {
            async fn creating(row: &mut ::laravel::model::Draft<Self>) -> ::laravel::Result<()> {
                if row.get(Self::site_id).is_none_or(|site| *site == 0) {
                    row.set(Self::site_id, $crate::support::sites::current_id());
                }
                Ok(())
            }

            async fn updating(&mut self, _changes: &::laravel::model::Changes<Self>) -> ::laravel::Result<()> {
                $crate::support::sites::ensure_writable(self.site_id)
            }

            async fn deleting(&self) -> ::laravel::Result<()> {
                $crate::support::sites::ensure_writable(self.site_id)
            }
        }

        impl $model {
            /// The current site's rows.
            pub fn on_site() -> ::laravel::db::Builder<Self> {
                Self::query().filter(Self::site_id.eq($crate::support::sites::current_id()))
            }
        }
    };
}
