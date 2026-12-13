//! Finds broken links in published pages. `links:check` (scheduled, or *Check now* in the admin)
//! collects every link from live pages and their translations, then checks each one:
//!
//! - **Internal** links (a path, or a URL on this site) against what the site serves: live pages,
//!   translations, posts, tags, the site's fixed routes, and old addresses that redirect.
//! - **External** links with `HEAD`, falling back to `GET` when a server refuses `HEAD`. Redirects
//!   are followed by hand (at most 5), and every hop must be a public address: links never make the
//!   server reach loopback, private networks or cloud metadata. Hosts are checked a few at a time,
//!   with a pause between requests to the same host, under a user agent naming the site.

use std::collections::{BTreeMap, BTreeSet};

use laravel::config::Section;
use laravel::db::{self, col, values};
use laravel::http::client::{self, reqwest};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::stream::{self, StreamExt};
use sha2::{Digest, Sha256};

use cms_kernel::config::cms::Cms;
use cms_kernel::support::public_urls::{PublicOnly, is_public};
use cms_kernel::support::settings;
use cms_module_pages::models::{Page, PageRedirect, PageTranslation, Tag};
use cms_module_pages::support::markdown;

use crate::models::Link;
use cms_kernel::support::sites;

#[derive(Debug, Clone, Section)]
pub struct LinkCheckConfig {
    /// Whether links are checked and Admin → Broken links is served.
    #[env("LINK_CHECKER_ENABLED", default = true)]
    pub enabled: bool,
    /// When `links:check` runs (cron, UTC); `off` stops it.
    #[env("SCHEDULE_LINKS", default = "0 4 * * *")]
    pub schedule: String,
    /// Hosts checked at the same time.
    #[env("LINK_CHECK_CONCURRENCY", default = 4)]
    pub concurrency: usize,
    /// Pause between two requests to the same host.
    #[env("LINK_CHECK_HOST_DELAY_MS", default = 1000)]
    pub host_delay_ms: u64,
    /// How long one request may take.
    #[env("LINK_CHECK_TIMEOUT_SECONDS", default = 10)]
    pub timeout_seconds: u64,
    /// Paths on this site that aren't pages the checker knows (a module's own routes, say),
    /// separated by commas; links starting with one are skipped rather than reported.
    #[env("LINK_CHECK_IGNORE")]
    pub ignore: Option<String>,
}

/// The site's routes that aren't content.
const SITE_ROUTES: [&str; 14] = [
    "/",
    "/blog",
    "/search",
    "/contact",
    "/feed.xml",
    "/sitemap.xml",
    "/robots.txt",
    "/manifest.webmanifest",
    "/api/docs",
    "/offline",
    "/login",
    "/register",
    "/forgot-password",
    "/settings/profile",
];

/// Files and generated images: served by the storage or the image routes, not checked here.
const FILE_PREFIXES: [&str; 8] = [
    "/storage/",
    "/media/",
    "/img/",
    "/build/",
    "/og/",
    "/icons/",
    "/documents/",
    "/files/",
];

/// Checks every link in published pages; queued by *Check now*.
#[derive(Queueable)]
pub struct CheckLinks;

#[job(tries = 1, timeout = 30.minutes())]
impl CheckLinks {
    async fn handle(self) -> laravel::Result<()> {
        check_all().await.map(|_| ())
    }
}

/// What one run found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub links: usize,
    pub broken: usize,
}

/// Checks each site's links in turn; returns the links checked and those broken, in all.
pub async fn check_every_site() -> laravel::Result<(usize, usize)> {
    let (mut links, mut broken) = (0, 0);
    for site in sites::ids().await? {
        sites::enter(site);
        let outcome = check_all().await?;
        links += outcome.links;
        broken += outcome.broken;
    }
    sites::leave();

    Ok((links, broken))
}

/// Checks the current site's links.
pub async fn check_all() -> laravel::Result<Outcome> {
    let broken_before = Link::broken().count().await?;
    let found = collect().await?;
    store(&found).await?;

    let links = Link::on_site().get().await?;
    let known = KnownPaths::load().await?;
    let config = laravel::config().section::<LinkCheckConfig>().clone();

    let mut external: BTreeMap<String, Vec<Link>> = BTreeMap::new();
    for link in links.iter().cloned() {
        match link.external {
            true => external.entry(host_of(&link.url)).or_default().push(link),
            false => {
                let (status, code, note) = match known.check(&link.url, &config) {
                    ("broken", ..) => match moved_target(&link.url).await? {
                        Some(target) => ("redirected", Some(301), Some(format!("Now at {target}"))),
                        None => known.check(&link.url, &config),
                    },
                    result => result,
                };
                save(link, status, code, note).await?;
            }
        }
    }

    let agent = user_agent().await?;
    let delay = config.host_delay_ms;
    let timeout = config.timeout_seconds;
    let results: Vec<laravel::Result<()>> = stream::iter(external.into_values())
        .map(|links| {
            let agent = agent.clone();
            async move {
                for (index, link) in links.into_iter().enumerate() {
                    if index > 0 && delay > 0 {
                        laravel::task::sleep((delay as i64).milliseconds()).await;
                    }
                    let (status, code, note) = check_external(&link.url, &agent, timeout).await;
                    save(link, status, code, note).await?;
                }
                Ok(())
            }
        })
        .buffer_unordered(config.concurrency.max(1))
        .collect()
        .await;
    for result in results {
        result?;
    }

    let broken = Link::broken().count().await?;
    if broken > broken_before {
        crate::notify_broken(broken).await;
    }

    Ok(Outcome {
        links: links.len(),
        broken: broken as usize,
    })
}

/// Every link in live pages, with the pages that contain it.
async fn collect() -> laravel::Result<BTreeMap<String, BTreeSet<u64>>> {
    let site = site_origins().await?;
    let mut found: BTreeMap<String, BTreeSet<u64>> = BTreeMap::new();

    for page in Page::live().get().await? {
        let translations = PageTranslation::query()
            .filter(PageTranslation::page_id.eq(page.id))
            .get()
            .await?;
        let bodies =
            std::iter::once(page.body.as_str()).chain(translations.iter().map(|translation| translation.body.as_str()));

        for body in bodies {
            for href in hrefs(&markdown::to_safe_html(body)) {
                if let Some(url) = normalize(&href, &site) {
                    found.entry(url).or_default().insert(page.id);
                }
            }
        }
    }

    Ok(found)
}

async fn store(found: &BTreeMap<String, BTreeSet<u64>>) -> laravel::Result<()> {
    let mut ids = Vec::new();

    for (url, pages) in found {
        let hash = hash(url);
        let link = match Link::on_site().filter(Link::url_hash.eq(&hash)).first().await? {
            Some(link) => link,
            None => {
                create!(Link {
                    url_hash: &hash,
                    url: url,
                    external: !url.starts_with('/'),
                    status: "unchecked",
                })
                .await?
            }
        };

        db::table("link_pages")
            .filter(col("link_id").eq(link.id))
            .delete()
            .await?;
        let rows: Vec<_> = pages
            .iter()
            .map(|page| values! { link_id: link.id, page_id: *page })
            .collect();
        db::table("link_pages").insert(rows).await?;
        ids.push(link.id);
    }

    // Links no page uses any more go, with their results.
    let gone = Link::on_site().filter(Link::id.is_not_in(ids.clone()));
    let gone: Vec<u64> = gone.pluck(Link::id).await?;
    if !gone.is_empty() {
        db::table("link_pages")
            .filter(col("link_id").is_in(gone.clone()))
            .delete()
            .await?;
        Link::on_site().filter(Link::id.is_in(gone)).delete().await?;
    }

    Ok(())
}

async fn save(mut link: Link, status: &str, code: Option<i64>, note: Option<String>) -> laravel::Result<()> {
    let note = note.map(|note| note.chars().take(255).collect::<String>());

    update!(link {
        status: status,
        status_code: code,
        note: note,
        checked_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

/// The `href`s in rendered HTML.
pub fn hrefs(html: &str) -> Vec<String> {
    html.split("href=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(|href| href.replace("&amp;", "&"))
        .collect()
}

/// The link as it's stored: a path for this site (no query or fragment), the URL without its
/// fragment for others, or `None` for anchors, `mailto:` and the like.
pub fn normalize(href: &str, site: &[String]) -> Option<String> {
    let href = href.trim();

    if href.starts_with('/') && !href.starts_with("//") {
        return Some(local_path(href));
    }

    let url = url::Url::parse(href).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }

    let origin = url.origin().ascii_serialization();
    if site.contains(&origin) {
        return Some(local_path(url.path()));
    }

    let mut url = url;
    url.set_fragment(None);
    let url = url.to_string();

    (url.len() <= 2048).then_some(url)
}

fn local_path(href: &str) -> String {
    let path = href.split(['?', '#']).next().unwrap_or("/");

    match path.len() > 1 {
        true => path.trim_end_matches('/').to_owned(),
        false => "/".to_owned(),
    }
}

/// The origins this site is reached on: `APP_URL` and `SITE_URL` for the default site, and each
/// other site's own address.
async fn site_origins() -> laravel::Result<Vec<String>> {
    let config = laravel::config();
    let own = sites::url_of(sites::current_id()).await?;
    Ok([
        Some(config.app.url.clone()),
        config.section::<Cms>().site_url.clone(),
        Some(own),
    ]
    .into_iter()
    .flatten()
    .filter_map(|url| url::Url::parse(&url).ok())
    .map(|url| url.origin().ascii_serialization())
    .collect())
}

fn hash(url: &str) -> String {
    hex::encode(Sha256::digest(url.as_bytes()))
}

fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default()
}

async fn user_agent() -> laravel::Result<String> {
    let name = settings::current().await?.site_name.clone();
    let site = site_origins().await?.into_iter().next().unwrap_or_default();

    Ok(format!("{name} link checker (+{site})"))
}

/// Paths the site serves right now.
struct KnownPaths {
    pages: BTreeSet<String>,
}

impl KnownPaths {
    async fn load() -> laravel::Result<Self> {
        let mut pages: BTreeSet<String> = SITE_ROUTES.iter().map(|path| (*path).to_owned()).collect();

        for page in Page::live().get().await? {
            pages.insert(page.url_in("", page.address()));
            for translation in PageTranslation::query()
                .filter(PageTranslation::page_id.eq(page.id))
                .get()
                .await?
            {
                pages.insert(page.url_in(&translation.locale, translation.address()));
            }
        }
        for tag in Tag::on_site().get().await? {
            pages.insert(format!("/tags/{}", tag.slug));
            pages.insert(format!("/tags/{}/feed.xml", tag.slug));
        }

        Ok(Self { pages })
    }

    fn check(&self, path: &str, config: &LinkCheckConfig) -> (&'static str, Option<i64>, Option<String>) {
        if self.pages.contains(path) {
            return ("ok", Some(200), None);
        }
        if FILE_PREFIXES.iter().any(|prefix| path.starts_with(prefix)) {
            return ("skipped", None, Some("Files aren't checked.".to_owned()));
        }
        let ignored = config.ignore.as_deref().unwrap_or_default();
        if ignored
            .split(',')
            .map(str::trim)
            .any(|prefix| !prefix.is_empty() && path.starts_with(prefix))
        {
            return ("skipped", None, Some("Ignored (LINK_CHECK_IGNORE).".to_owned()));
        }

        ("broken", Some(404), Some("No page lives at this address.".to_owned()))
    }
}

/// Old addresses: a page that moved still answers, through a redirect.
async fn moved_target(path: &str) -> laravel::Result<Option<String>> {
    let Some(slug) = path.strip_prefix("/pages/") else {
        return Ok(None);
    };

    PageRedirect::target("", slug).await
}

/// Follows redirects by hand so every hop is checked before it's requested.
async fn check_external(url: &str, agent: &str, timeout: u64) -> (&'static str, Option<i64>, Option<String>) {
    let mut current = url.to_owned();

    for _ in 0..=5 {
        let Ok(parsed) = url::Url::parse(&current) else {
            return ("broken", None, Some("Not a valid address.".to_owned()));
        };
        if !is_public_url(&parsed) {
            return (
                "skipped",
                None,
                Some("Points at a private or local address.".to_owned()),
            );
        }

        let mut response = request(client::head(&current), agent, timeout).await;
        let refused = |response: &Result<client::Response, client::Error>| match response {
            Ok(response) => !response.successful() && !response.redirect(),
            Err(_) => true,
        };
        if refused(&response) {
            response = request(client::get(&current), agent, timeout).await;
        }

        let response = match response {
            Ok(response) => response,
            Err(error) if error.is_timeout() => return ("broken", None, Some("Timed out.".to_owned())),
            Err(_) => return ("broken", None, Some("Couldn't connect.".to_owned())),
        };
        let code = Some(i64::from(response.status().as_u16()));

        if response.redirect() {
            let Some(next) = response
                .header("location")
                .and_then(|location| parsed.join(location).ok())
            else {
                return ("broken", code, Some("Redirects nowhere.".to_owned()));
            };
            current = next.to_string();
            continue;
        }
        if response.successful() {
            return match current == url {
                true => ("ok", code, None),
                false => ("redirected", code, Some(format!("Now at {current}"))),
            };
        }

        return ("broken", code, Some(format!("Answered {}.", response.status())));
    }

    ("broken", None, Some("Too many redirects.".to_owned()))
}

async fn request(
    request: client::PendingRequest,
    agent: &str,
    timeout: u64,
) -> Result<client::Response, client::Error> {
    request
        .header("user-agent", agent)
        .timeout((timeout as i64).seconds())
        .configure_transport(|transport| {
            transport
                .redirect(reqwest::redirect::Policy::none())
                .dns_resolver(PublicOnly)
        })
        .send()
        .await
}

fn is_public_url(url: &url::Url) -> bool {
    if !matches!(url.scheme(), "http" | "https") || !url.username().is_empty() || url.password().is_some() {
        return false;
    }

    match url.host() {
        Some(url::Host::Domain(domain)) => {
            let domain = domain.trim_end_matches('.').to_ascii_lowercase();
            !(domain == "localhost"
                || domain.ends_with(".localhost")
                || domain.ends_with(".internal")
                || !domain.contains('.'))
        }
        Some(url::Host::Ipv4(ip)) => is_public(ip.into()),
        Some(url::Host::Ipv6(ip)) => is_public(ip.into()),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_normalized() {
        let site = vec!["https://cms.example".to_owned()];

        assert_eq!(
            normalize("/pages/about/?x=1#top", &site).as_deref(),
            Some("/pages/about")
        );
        assert_eq!(normalize("https://cms.example/blog/", &site).as_deref(), Some("/blog"));
        assert_eq!(
            normalize("https://other.example/a?b=1#c", &site).as_deref(),
            Some("https://other.example/a?b=1")
        );
        for skipped in [
            "#top",
            "mailto:a@b.example",
            "tel:123",
            "javascript:alert(1)",
            "//cdn.example/x",
        ] {
            assert_eq!(normalize(skipped, &site), None, "{skipped}");
        }
    }

    #[test]
    fn only_public_addresses_are_requested() {
        for url in ["https://example.org/", "http://93.184.216.34/"] {
            assert!(is_public_url(&url::Url::parse(url).unwrap()), "{url}");
        }
        for url in [
            "http://localhost/",
            "http://127.0.0.1/",
            "http://10.0.0.1/",
            "http://169.254.169.254/latest",
            "http://[::1]/",
            "http://redis/",
            "ftp://example.org/",
            "https://user:pw@example.org/",
        ] {
            assert!(!is_public_url(&url::Url::parse(url).unwrap()), "{url}");
        }
    }

    #[test]
    fn finds_hrefs() {
        assert_eq!(
            hrefs(r#"<p><a href="/a">A</a> <a href="https://x.example/?a=1&amp;b=2">B</a></p>"#),
            vec!["/a".to_owned(), "https://x.example/?a=1&b=2".to_owned()]
        );
    }
}
