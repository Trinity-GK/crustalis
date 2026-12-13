//! Page-view analytics without cookies, third-party scripts or personal data, so no consent banner.
//!
//! Each public page view is buffered in memory and written in batches to `page_views` as the day,
//! the path, the referring site's host and a visitor hash. The hash is SHA-256 of a salt that is
//! random per day and lives only in the cache, with the address, browser and site: the same visitor
//! counts once a day, and after the salt expires nobody (us included) can link a hash back to them
//! or to the next day's. `analytics:aggregate` (scheduled) rolls those rows up into daily totals for
//! the site, per path and per referrer, then deletes raw rows older than yesterday.
//!
//! A view also keeps the visitor's country, looked up in a local database (`countries`) and never
//! with the address kept, and a campaign's `utm_source`, `utm_medium` and `utm_campaign` when the
//! link had them. Both roll up as counts per day.

use std::net::IpAddr;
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
    /// Whether views keep the visitor's country, from a local database (see `countries`).
    #[env("ANALYTICS_COUNTRIES", default = true)]
    pub countries: bool,
    /// Where the country database is kept.
    #[env("ANALYTICS_GEOIP_DATABASE", default = "storage/app/geoip/country.mmdb")]
    pub geoip_database: String,
    /// A MaxMind account and GeoLite2 licence key, to use MaxMind's database instead of DB-IP's.
    #[env("ANALYTICS_MAXMIND_ACCOUNT_ID", default = "")]
    pub maxmind_account_id: String,
    #[env("ANALYTICS_MAXMIND_LICENSE_KEY", default = "")]
    pub maxmind_license_key: String,
    /// When `analytics:geoip` checks the country database is there and current (cron, UTC).
    #[env("SCHEDULE_ANALYTICS_GEOIP", default = "23 4 * * *")]
    pub geoip_schedule: String,
    /// Whether visitors' browsers report Core Web Vitals.
    #[env("ANALYTICS_WEB_VITALS", default = true)]
    pub vitals: bool,
}

/// One buffered view.
#[derive(Clone, Debug)]
struct View {
    site_id: u64,
    day: String,
    path: String,
    referrer: Option<String>,
    visitor: String,
    country: Option<String>,
    campaign: Option<Campaign>,
    at: laravel::time::Timestamp,
}

/// A link's `utm_` parameters, lowercased; a missing one is empty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Campaign {
    pub source: String,
    pub medium: String,
    pub campaign: String,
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
        visitor: visitor_hash(&view.day, &view.ip.to_string(), &view.agent, &view.host).await?,
        country: crate::countries::of(view.ip),
        day: view.day,
        path: view.path,
        referrer: view.referrer,
        campaign: view.campaign,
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
    campaign: Option<Campaign>,
    ip: IpAddr,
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
        campaign: request.uri().query().and_then(campaign),
        ip: request.ip(),
        agent: agent.to_owned(),
        host,
    })
}

/// The campaign a link's query names, if it names one.
pub fn campaign(query: &str) -> Option<Campaign> {
    let mut found = Campaign::default();
    for (key, value) in url::form_urlencoded::parse(query.as_bytes()) {
        let slot = match key.as_ref() {
            "utm_source" => &mut found.source,
            "utm_medium" => &mut found.medium,
            "utm_campaign" => &mut found.campaign,
            _ => continue,
        };
        *slot = value.trim().to_lowercase().chars().take(100).collect();
    }

    (found != Campaign::default()).then_some(found)
}

/// A visitor a beacon from the site counts for: today, their daily hash and the site, or `None`
/// for bots, staff, and while counting is off.
pub struct Visit {
    pub site_id: u64,
    pub day: String,
    pub visitor: String,
}

pub async fn visit(auth: &Auth<User>, request: &Request) -> laravel::Result<Option<Visit>> {
    let agent = request.header("user-agent").unwrap_or_default();
    if is_bot(agent) || !crate::counting().await? {
        return Ok(None);
    }
    if let Some(user) = auth.user().await?
        && user.can_do(Permission::AdminAccess).await?
    {
        return Ok(None);
    }

    let host = request.header("host").unwrap_or_default().to_ascii_lowercase();
    let day = today();

    Ok(Some(Visit {
        site_id: sites::for_host(&host).await?,
        visitor: visitor_hash(&day, &request.ip().to_string(), agent, &host).await?,
        day,
    }))
}

/// Account screens, feeds, images and other machinery aren't pages people read.
pub fn is_counted_path(path: &str) -> bool {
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
                country: view.country.as_deref(),
                utm_source: view.campaign.as_ref().map(|campaign| campaign.source.as_str()),
                utm_medium: view.campaign.as_ref().map(|campaign| campaign.medium.as_str()),
                utm_campaign: view.campaign.as_ref().map(|campaign| campaign.campaign.as_str()),
                created_at: view.at,
            }
        })
        .collect();
    db::table("page_views").insert(rows).await?;

    Ok(())
}

/// Rolls raw views up into daily totals per path, referrer, country and campaign (recounting each
/// day that still has raw rows), then deletes raw rows from before yesterday, and does the same for
/// goals and Web Vitals. Returns the views deleted.
pub async fn aggregate() -> laravel::Result<u64> {
    let days: Vec<String> = db::table("page_views").select(["day"]).distinct().pluck("day").await?;

    for day in &days {
        db::transaction(async |_| {
            db::table("page_view_days")
                .filter(col("day").eq(day.as_str()))
                .delete()
                .await?;
            db::table("page_view_days")
                .insert_using(
                    ["site_id", "day", "views", "visitors"],
                    db::table("page_views")
                        .select((
                            "site_id",
                            "day",
                            col("*").count().alias("views"),
                            col("visitor").count_distinct().alias("visitors"),
                        ))
                        .filter(col("day").eq(day.as_str()))
                        .group_by(["site_id", "day"]),
                )
                .await?;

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

            db::table("page_view_countries")
                .filter(col("day").eq(day.as_str()))
                .delete()
                .await?;
            db::table("page_view_countries")
                .insert_using(
                    ["site_id", "day", "country", "views", "visitors"],
                    db::table("page_views")
                        .select((
                            "site_id",
                            "day",
                            "country",
                            col("*").count().alias("views"),
                            col("visitor").count_distinct().alias("visitors"),
                        ))
                        .filter(col("day").eq(day.as_str()) & col("country").is_not_null())
                        .group_by(["site_id", "day", "country"]),
                )
                .await?;

            // A view with a campaign has all three parts, empty when the link left one out.
            db::table("page_view_campaigns")
                .filter(col("day").eq(day.as_str()))
                .delete()
                .await?;
            db::table("page_view_campaigns")
                .insert_using(
                    ["site_id", "day", "source", "medium", "campaign", "views", "visitors"],
                    db::table("page_views")
                        .select((
                            "site_id",
                            "day",
                            "utm_source",
                            "utm_medium",
                            "utm_campaign",
                            col("*").count().alias("views"),
                            col("visitor").count_distinct().alias("visitors"),
                        ))
                        .filter(col("day").eq(day.as_str()) & col("utm_source").is_not_null())
                        .group_by(["site_id", "day", "utm_source", "utm_medium", "utm_campaign"]),
                )
                .await?;

            Ok(())
        })
        .await?;
    }

    let yesterday = laravel::now().minus(1.days()).format("%Y-%m-%d").to_string();
    let pruned = db::table("page_views")
        .filter(col("day").lt(yesterday.as_str()))
        .delete()
        .await?;

    crate::goals::aggregate(&yesterday).await?;
    crate::vitals::aggregate(&yesterday).await?;

    Ok(pruned)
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
    pub countries: Vec<TopCountry>,
    /// Where the countries come from, to credit it; `None` when countries are off.
    pub country_source: Option<crate::countries::Source>,
    pub campaigns: Vec<TopCampaign>,
    pub goals: Vec<crate::goals::GoalResult>,
    /// The pages with the slowest 75th-percentile LCP.
    pub slow_pages: Vec<crate::vitals::SlowPage>,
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

#[derive(Debug, Serialize, TS, db::FromRow)]
pub struct TopCountry {
    /// Two letters, like `NL`.
    pub country: String,
    #[ts(type = "number")]
    pub views: i64,
    #[ts(type = "number")]
    pub visitors: i64,
}

#[derive(Debug, Serialize, TS, db::FromRow)]
pub struct TopCampaign {
    pub source: String,
    pub medium: String,
    pub campaign: String,
    #[ts(type = "number")]
    pub views: i64,
    #[ts(type = "number")]
    pub visitors: i64,
}

pub async fn summary() -> laravel::Result<AnalyticsSummary> {
    Ok(AnalyticsSummary {
        last7: totals(7).await?,
        last30: totals(30).await?,
        top_pages: top_pages(30, 10).await?,
        top_referrers: top_referrers(30, 10).await?,
        countries: top_countries(30, 10).await?,
        country_source: crate::countries::source(),
        campaigns: top_campaigns(30, 10).await?,
        goals: crate::goals::results(30).await?,
        slow_pages: crate::vitals::slowest(30, 5).await?,
    })
}

/// The first day of the last `days` days, today included.
pub fn since(days: i64) -> String {
    laravel::now().minus((days - 1).days()).format("%Y-%m-%d").to_string()
}

/// Views and visitors over the last `days` days.
pub async fn totals(days: i64) -> laravel::Result<AnalyticsTotals> {
    let views: Option<i64> = db::table("page_view_days")
        .filter(col("site_id").eq(sites::current_id()) & col("day").ge(since(days)))
        .sum("views")
        .await?;
    let visitors: Option<i64> = db::table("page_view_days")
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

/// The `count` countries most views came from over the last `days` days.
pub async fn top_countries(days: i64, count: u64) -> laravel::Result<Vec<TopCountry>> {
    db::table("page_view_countries")
        .select((
            "country",
            col("views").sum().alias("views"),
            col("visitors").sum().alias("visitors"),
        ))
        .filter(col("site_id").eq(sites::current_id()) & col("day").ge(since(days)))
        .group_by(["country"])
        .order_by(col("views").sum().desc())
        .order_by("country")
        .limit(count)
        .get()
        .await
}

/// The `count` campaigns that brought the most views over the last `days` days.
pub async fn top_campaigns(days: i64, count: u64) -> laravel::Result<Vec<TopCampaign>> {
    db::table("page_view_campaigns")
        .select((
            "source",
            "medium",
            "campaign",
            col("views").sum().alias("views"),
            col("visitors").sum().alias("visitors"),
        ))
        .filter(col("site_id").eq(sites::current_id()) & col("day").ge(since(days)))
        .group_by(["source", "medium", "campaign"])
        .order_by(col("views").sum().desc())
        .order_by("source")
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
    fn reads_a_campaign_from_the_query() {
        assert_eq!(
            campaign("utm_source=Newsletter&utm_medium=email&utm_campaign=Spring%20Sale&x=1"),
            Some(Campaign {
                source: "newsletter".into(),
                medium: "email".into(),
                campaign: "spring sale".into(),
            })
        );
        assert_eq!(
            campaign("utm_source=mastodon"),
            Some(Campaign {
                source: "mastodon".into(),
                ..Campaign::default()
            })
        );
        assert_eq!(campaign("page=2"), None);
        assert_eq!(campaign("utm_source=&utm_medium="), None);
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
