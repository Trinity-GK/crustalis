//! Page-view analytics without cookies, third-party scripts or personal data, so no consent banner.
//!
//! Each public page view is buffered in memory and written in batches to `page_views` as the day,
//! the path, the referring site's host and a visitor hash. The hash is SHA-256 of a salt that is
//! random per day and lives only in the cache, with the address, browser and site: the same visitor
//! counts once a day, and after the salt expires nobody (us included) can link a hash back to them
//! or to the next day's. `analytics:aggregate` (scheduled) rolls those rows up into daily totals per
//! path and per referrer, then deletes raw rows older than yesterday.

use std::sync::Mutex;

use laravel::auth::Auth;
use laravel::cache;
use laravel::config::Section;
use laravel::db::{self, col, values};
use laravel::http::{Next, middleware};
use laravel::prelude::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use ts_rs::TS;

use cms_kernel::config::cms::AppRole;
use cms_kernel::models::{Permission, User};
use cms_kernel::support::bots::is_bot;
use cms_kernel::support::sites;

#[derive(Debug, Clone, Section)]
pub struct AnalyticsConfig {
    /// Whether page views are counted and the overview shows them; staff can also pause
    /// counting under Admin → Settings → Analytics.
    #[env("ANALYTICS_ENABLED", default = true)]
    pub enabled: bool,
    /// When `analytics:aggregate` runs (cron, UTC); `off` stops it.
    #[env("SCHEDULE_ANALYTICS", default = "*/10 * * * *")]
    pub schedule: String,
    /// Views kept in memory before they're written together; 1 writes each view as it happens.
    #[env("ANALYTICS_BATCH_SIZE", default = 25)]
    pub batch_size: usize,
    /// A batch is also written once its oldest view is this old, on the next view.
    #[env("ANALYTICS_FLUSH_SECONDS", default = 10)]
    pub flush_seconds: i64,
}

/// One buffered view.
#[derive(Clone, Debug)]
struct View {
    site_id: u64,
    day: String,
    path: String,
    referrer: Option<String>,
    visitor: String,
    at: laravel::time::Timestamp,
}

static BUFFER: Mutex<Vec<View>> = Mutex::new(Vec::new());

/// Counts successful page views on the public site, after the response is ready.
#[middleware]
pub async fn count_page_views(auth: Auth<User>, request: Request, next: Next) -> laravel::Result<Response> {
    let view = candidate(&request);
    let response = next.run(request).await;

    let Some(view) = view else {
        return Ok(response);
    };
    if !is_page(&response) || !crate::counting().await? {
        return Ok(response);
    }
    if let Some(user) = auth.user().await?
        && user.can_do(Permission::AdminAccess).await?
    {
        return Ok(response);
    }

    let view = View {
        site_id: sites::for_host(&view.host).await?,
        visitor: visitor_hash(&view.day, &view.ip, &view.agent, &view.host).await?,
        day: view.day,
        path: view.path,
        referrer: view.referrer,
        at: laravel::now().timestamp(),
    };
    if let Err(error) = record(view).await {
        tracing::warn!(%error, "page views couldn't be saved");
    }

    Ok(response)
}

/// What a request contributes before the handler runs, or `None` when it's never a page view.
struct Candidate {
    day: String,
    path: String,
    referrer: Option<String>,
    ip: String,
    agent: String,
    host: String,
}

fn candidate(request: &Request) -> Option<Candidate> {
    let path = request.path();

    if request.method().as_str() != "GET" || AppRole::current().is_admin_path(path) || !is_counted_path(path) {
        return None;
    }
    // Prefetches and Inertia's partial reloads aren't someone looking at a page.
    let prefetch = ["purpose", "sec-purpose", "x-moz"]
        .iter()
        .any(|header| request.header(*header).is_some_and(|value| value.contains("prefetch")));
    if prefetch || request.header("x-inertia-partial-data").is_some() {
        return None;
    }

    let agent = request.header("user-agent").unwrap_or_default();
    if is_bot(agent) {
        return None;
    }

    let host = request.header("host").unwrap_or_default().to_ascii_lowercase();
    let referrer = request
        .header("referer")
        .and_then(referrer_host)
        .filter(|referrer| *referrer != host_name(&host));

    Some(Candidate {
        day: today(),
        path: path.chars().take(255).collect(),
        referrer,
        ip: request.ip().to_string(),
        agent: agent.to_owned(),
        host,
    })
}

/// Account screens, feeds, images and other machinery aren't pages people read.
fn is_counted_path(path: &str) -> bool {
    const SKIPPED: [&str; 19] = [
        "/settings",
        "/login",
        "/logout",
        "/register",
        "/forgot-password",
        "/reset-password",
        "/verify-email",
        "/confirm-password",
        "/two-factor",
        "/magic-link",
        "/passkeys",
        "/auth/",
        "/impersonate",
        "/offline",
        "/api/",
        "/og/",
        "/icons/",
        "/preview/",
        "/newsletter/",
    ];

    let last = path.rsplit('/').next().unwrap_or_default();

    !SKIPPED.iter().any(|skipped| path.starts_with(skipped))
        && !last.contains('.')
        && !matches!(path, "/up" | "/health" | "/api")
        // Secret links (a preview's, an unsubscribe link's) would show on the dashboard.
        && !cms_kernel::support::request_info::has_token(path)
}

/// A full HTML page, or an Inertia visit to one.
fn is_page(response: &Response) -> bool {
    let headers = response.headers();
    let html = headers
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/html"));

    response.status().as_u16() == 200 && (html || headers.contains_key("x-inertia"))
}

/// The referring site's host, like `news.ycombinator.com`, without `www.` or a port.
pub fn referrer_host(referer: &str) -> Option<String> {
    let (scheme, rest) = referer.trim().split_once("://")?;
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority.rsplit('@').next()?;
    let host = host_name(&host.to_ascii_lowercase()).to_owned();

    (!host.is_empty()).then(|| host.trim_start_matches("www.").chars().take(255).collect())
}

fn host_name(host: &str) -> &str {
    let host = host.trim_start_matches("www.");

    match host.starts_with('[') {
        true => host
            .split(']')
            .next()
            .map_or(host, |inner| inner.trim_start_matches('[')),
        false => host.split(':').next().unwrap_or(host),
    }
}

fn today() -> String {
    laravel::now().format("%Y-%m-%d").to_string()
}

/// The day's salt, made by whichever request needs it first and gone from the cache two days later.
async fn salt(day: &str) -> laravel::Result<String> {
    let key = format!("analytics:salt:{day}");

    if let Some(salt) = cache::get::<String>(&key).await? {
        return Ok(salt);
    }

    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| laravel::Error::msg(error.to_string()))?;
    cache::add(&key, hex::encode(bytes), 2.days()).await?;

    Ok(cache::get::<String>(&key).await?.unwrap_or_else(|| hex::encode(bytes)))
}

pub async fn visitor_hash(day: &str, ip: &str, agent: &str, host: &str) -> laravel::Result<String> {
    let salt = salt(day).await?;
    let digest = Sha256::new()
        .chain_update(salt)
        .chain_update([0])
        .chain_update(host)
        .chain_update([0])
        .chain_update(ip)
        .chain_update([0])
        .chain_update(agent)
        .finalize();

    Ok(hex::encode(&digest[..8]))
}

async fn record(view: View) -> laravel::Result<()> {
    let config = laravel::config().section::<AnalyticsConfig>().clone();

    if config.batch_size <= 1 {
        return write(vec![view]).await;
    }

    let batch = {
        let mut buffer = BUFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        buffer.push(view);

        let stale = buffer.first().is_some_and(|oldest| {
            laravel::now().timestamp().as_second() - oldest.at.as_second() >= config.flush_seconds
        });

        match buffer.len() >= config.batch_size || stale {
            true => std::mem::take(&mut *buffer),
            false => Vec::new(),
        }
    };

    write(batch).await
}

/// Writes whatever is buffered in this process now.
pub async fn flush() -> laravel::Result<()> {
    let batch = std::mem::take(&mut *BUFFER.lock().unwrap_or_else(|poisoned| poisoned.into_inner()));

    write(batch).await
}

async fn write(views: Vec<View>) -> laravel::Result<()> {
    if views.is_empty() {
        return Ok(());
    }

    let rows: Vec<_> = views
        .iter()
        .map(|view| {
            values! {
                site_id: view.site_id,
                day: view.day.as_str(),
                path: view.path.as_str(),
                referrer: view.referrer.as_deref(),
                visitor: view.visitor.as_str(),
                created_at: view.at,
            }
        })
        .collect();
    db::table("page_views").insert(rows).await?;

    Ok(())
}

/// Rolls raw views up into `page_view_totals` and `page_view_referrers` (recounting each day that
/// still has raw rows), then deletes raw rows from before yesterday. Returns the rows deleted.
pub async fn aggregate() -> laravel::Result<u64> {
    let days: Vec<String> = db::table("page_views").select(["day"]).distinct().pluck("day").await?;

    for day in &days {
        db::transaction(async |_| {
            db::table("page_view_totals")
                .filter(col("day").eq(day.as_str()))
                .delete()
                .await?;
            db::table("page_view_totals")
                .insert_using(
                    ["site_id", "day", "path", "views", "visitors"],
                    db::table("page_views")
                        .select((
                            "site_id",
                            "day",
                            "path",
                            col("*").count().alias("views"),
                            col("visitor").count_distinct().alias("visitors"),
                        ))
                        .filter(col("day").eq(day.as_str()))
                        .group_by(["site_id", "day", "path"]),
                )
                .await?;

            db::table("page_view_referrers")
                .filter(col("day").eq(day.as_str()))
                .delete()
                .await?;
            db::table("page_view_referrers")
                .insert_using(
                    ["site_id", "day", "host", "views"],
                    db::table("page_views")
                        .select(("site_id", "day", "referrer", col("*").count().alias("views")))
                        .filter(col("day").eq(day.as_str()) & col("referrer").is_not_null())
                        .group_by(["site_id", "day", "referrer"]),
                )
                .await?;

            Ok(())
        })
        .await?;
    }

    let yesterday = laravel::now().minus(1.days()).format("%Y-%m-%d").to_string();

    db::table("page_views").filter(col("day").lt(yesterday)).delete().await
}

/// The overview's numbers, from the daily totals.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AnalyticsSummary {
    pub last7: AnalyticsTotals,
    pub last30: AnalyticsTotals,
    /// The last 30 days.
    pub top_pages: Vec<TopPage>,
    pub top_referrers: Vec<TopReferrer>,
}

#[derive(Debug, Default, Serialize, TS, db::FromRow)]
pub struct AnalyticsTotals {
    #[ts(type = "number")]
    pub views: i64,
    /// Unique visitors per day, added up: the same person on two days counts twice.
    #[ts(type = "number")]
    pub visitors: i64,
}

#[derive(Debug, Serialize, TS, db::FromRow)]
pub struct TopPage {
    pub path: String,
    #[ts(type = "number")]
    pub views: i64,
    #[ts(type = "number")]
    pub visitors: i64,
}

#[derive(Debug, Serialize, TS, db::FromRow)]
pub struct TopReferrer {
    pub host: String,
    #[ts(type = "number")]
    pub views: i64,
}

pub async fn summary() -> laravel::Result<AnalyticsSummary> {
    Ok(AnalyticsSummary {
        last7: totals(7).await?,
        last30: totals(30).await?,
        top_pages: top_pages(30, 10).await?,
        top_referrers: top_referrers(30, 10).await?,
    })
}

/// The first day of the last `days` days, today included.
fn since(days: i64) -> String {
    laravel::now().minus((days - 1).days()).format("%Y-%m-%d").to_string()
}

/// Views and visitors over the last `days` days.
pub async fn totals(days: i64) -> laravel::Result<AnalyticsTotals> {
    let views: Option<i64> = db::table("page_view_totals")
        .filter(col("site_id").eq(sites::current_id()) & col("day").ge(since(days)))
        .sum("views")
        .await?;
    let visitors: Option<i64> = db::table("page_view_totals")
        .filter(col("site_id").eq(sites::current_id()) & col("day").ge(since(days)))
        .sum("visitors")
        .await?;

    Ok(AnalyticsTotals {
        views: views.unwrap_or_default(),
        visitors: visitors.unwrap_or_default(),
    })
}

/// The `count` most viewed paths over the last `days` days.
pub async fn top_pages(days: i64, count: u64) -> laravel::Result<Vec<TopPage>> {
    db::table("page_view_totals")
        .select((
            "path",
            col("views").sum().alias("views"),
            col("visitors").sum().alias("visitors"),
        ))
        .filter(col("site_id").eq(sites::current_id()) & col("day").ge(since(days)))
        .group_by(["path"])
        .order_by(col("views").sum().desc())
        .order_by("path")
        .limit(count)
        .get()
        .await
}

/// The `count` sites that sent the most views over the last `days` days.
pub async fn top_referrers(days: i64, count: u64) -> laravel::Result<Vec<TopReferrer>> {
    db::table("page_view_referrers")
        .select(("host", col("views").sum().alias("views")))
        .filter(col("site_id").eq(sites::current_id()) & col("day").ge(since(days)))
        .group_by(["host"])
        .order_by(col("views").sum().desc())
        .order_by("host")
        .limit(count)
        .get()
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_referring_host() {
        assert_eq!(
            referrer_host("https://www.Example.com:8443/a/b?q=secret").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            referrer_host("https://user:pass@news.example.org/").as_deref(),
            Some("news.example.org")
        );
        assert_eq!(referrer_host("android-app://com.example"), None);
        assert_eq!(referrer_host("not a url"), None);
    }

    #[test]
    fn skips_machinery() {
        assert!(is_counted_path("/"));
        assert!(is_counted_path("/pages/about"));
        assert!(!is_counted_path("/settings/profile"));
        assert!(!is_counted_path("/feed.xml"));
        assert!(!is_counted_path("/build/app.js"));
        assert!(!is_counted_path("/up"));
        assert!(!is_counted_path("/preview/Ab3dEf6hIj9kLm2nOp5qRs8tUv1wXy4z"));
        assert!(!is_counted_path("/newsletter/confirm/abc"));
    }
}
