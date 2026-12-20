//! Serves visitors' pages from a cache until the data they show changes. Staff choose the routes
//! under Admin → Settings → Response cache (`response_cache.manage`); `serve` answers guests from the
//! cache and `changes` empties it when a write commits. See docs/features/response-cache.md.
//! Off with `RESPONSE_CACHE_ENABLED=false`, removed with `npm run module:remove response_cache`.

pub mod admin;
pub mod changes;
pub mod rules;
pub mod serve;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use laravel::auth::Authenticate;
use laravel::cache;
use laravel::config::cache::{Cache, StoreConfig};
use laravel::config::{Config, Section};
use laravel::http::MiddlewareGroup;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use cms_kernel::config::cms::AppRole;
use cms_kernel::http::middleware::{require_permission, require_staff_two_factor, require_verified_email};
use cms_kernel::http::precognition::precognitive;
use cms_kernel::models::Permission;
use cms_kernel::modules::{Check, Extensions, Module, SeedHooks};
use cms_kernel::support::i18n::Bundle;
use cms_kernel::support::sites;

use crate::changes::Changes;
use crate::rules::Rules;

pub static MODULE: ResponseCache = ResponseCache;

pub struct ResponseCache;

/// Staff need this for the module's admin page; grant it in Admin → Roles (admins hold it already).
pub const MANAGE: Permission = Permission::Module("response_cache.manage");

#[derive(Debug, Clone, Section)]
pub struct ResponseCacheConfig {
    /// Whether pages are cached and the module's screen is served.
    #[env("RESPONSE_CACHE_ENABLED", default = true)]
    pub enabled: bool,
}

/// Whether the module is on (its middleware runs for every installed module and checks this).
pub fn enabled() -> bool {
    laravel::config().section::<ResponseCacheConfig>().enabled
}

/// A site's rules, and the data and content versions they were read at.
type ReadRules = ((i64, i64), Arc<Rules>);

/// This application's cache state, kept in its config: each test's application has its own.
#[derive(Clone, Default)]
pub struct State {
    pub changes: Changes,
    rules: Arc<Mutex<HashMap<u64, ReadRules>>>,
    pub stats: Stats,
}

impl State {
    pub fn current() -> Option<Self> {
        laravel::config().get::<Self>().cloned()
    }

    /// The site's rules, read again only when the data or the site's content changed.
    async fn rules(&self, site: u64, versions: (i64, i64)) -> laravel::Result<Arc<Rules>> {
        if let Some((read, rules)) = self.rules.lock().unwrap_or_else(PoisonError::into_inner).get(&site)
            && *read == versions
        {
            return Ok(Arc::clone(rules));
        }
        let rules = Arc::new(Rules::of_site().await?);
        self.rules
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(site, (versions, Arc::clone(&rules)));

        Ok(rules)
    }
}

/// How the cache answered on each site, counted by every process together: each keeps its counts
/// here and adds them to the cache store's at most every [`PUBLISH_EVERY`], so counting costs a
/// page nothing.
#[derive(Clone, Default)]
pub struct Stats {
    unpublished: Arc<Mutex<HashMap<u64, Arc<Counts>>>>,
    published_at: Arc<Mutex<Option<Instant>>>,
}

const PUBLISH_EVERY: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Counts {
    hits: AtomicU64,
    misses: AtomicU64,
    stored: AtomicU64,
}

/// What [`Stats::of_site`] returns, for the admin screen.
#[derive(Serialize, TS)]
#[ts(export, rename = "ResponseCacheStats")]
pub struct SiteStats {
    #[ts(type = "number")]
    pub hits: u64,
    #[ts(type = "number")]
    pub misses: u64,
    #[ts(type = "number")]
    pub stored: u64,
    /// When counting began, or `null` before the first visit.
    #[ts(type = "string | null")]
    pub since: Option<Timestamp>,
}

impl Stats {
    pub fn hit(&self) {
        self.count(|counts| &counts.hits);
    }

    pub fn miss(&self) {
        self.count(|counts| &counts.misses);
    }

    pub fn stored(&self) {
        self.count(|counts| &counts.stored);
    }

    fn count(&self, which: fn(&Counts) -> &AtomicU64) {
        let counts = Arc::clone(
            self.unpublished
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(sites::current_id())
                .or_default(),
        );
        which(&counts).fetch_add(1, Ordering::Relaxed);

        let mut published_at = self.published_at.lock().unwrap_or_else(PoisonError::into_inner);
        if published_at.is_none_or(|at| at.elapsed() >= PUBLISH_EVERY) {
            *published_at = Some(Instant::now());
            let stats = self.clone();
            // Shutting down: the counts since the last publish are lost, which a count can afford.
            let _ = laravel::task::background(async move {
                stats.publish().await;
                Ok(())
            });
        }
    }

    /// Adds this process's counts to the cache store's.
    async fn publish(&self) {
        let sites: Vec<(u64, Arc<Counts>)> = self
            .unpublished
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(site, counts)| (*site, Arc::clone(counts)))
            .collect();

        for (site, counts) in sites {
            let amounts = [
                ("hits", &counts.hits),
                ("misses", &counts.misses),
                ("stored", &counts.stored),
            ]
            .map(|(name, count)| (name, count.swap(0, Ordering::Relaxed)));
            if amounts.iter().all(|(_, amount)| *amount == 0) {
                continue;
            }
            let prefix = Self::prefix(site);
            let added = async {
                cache::add(&format!("{prefix}:since"), laravel::now().timestamp(), KEEP).await?;
                for (name, amount) in amounts.into_iter().filter(|(_, amount)| *amount > 0) {
                    cache::increment_or_add(&format!("{prefix}:{name}"), amount as i64, KEEP).await?;
                }
                Ok::<(), laravel::Error>(())
            };
            if let Err(error) = added.await {
                tracing::warn!(%error, "the response cache's counts couldn't be kept");
            }
        }
    }

    fn prefix(site: u64) -> String {
        format!("response_cache:stats:{site}")
    }

    /// The current site's counts from every process.
    pub async fn of_site(&self) -> laravel::Result<SiteStats> {
        self.publish().await;
        let prefix = Self::prefix(sites::current_id());
        let counts: Vec<Option<i64>> =
            cache::many(["hits", "misses", "stored"].map(|name| format!("{prefix}:{name}"))).await?;
        let count = |index: usize| counts[index].unwrap_or(0).max(0) as u64;

        Ok(SiteStats {
            hits: count(0),
            misses: count(1),
            stored: count(2),
            since: cache::get(&format!("{prefix}:since")).await?,
        })
    }
}

/// How long shared counts are kept.
const KEEP: Duration = Duration::from_secs(3650 * 24 * 60 * 60);

impl Module for ResponseCache {
    fn name(&self) -> &'static str {
        "response_cache"
    }

    fn extend(&'static self, extensions: &mut Extensions) {
        extensions.add::<dyn SeedHooks>(self);
    }

    fn enabled(&self, config: &Config) -> bool {
        config.section::<ResponseCacheConfig>().enabled
    }

    fn configure(&self, config: &mut Config) {
        config.set(State::default());
    }

    /// Watches the application's writes from the start.
    fn booted<'a>(&'a self) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async {
            if let Some(state) = State::current() {
                state.changes.listen();
            }
        })
    }

    /// A cache only this process sees can't hear of another's writes: a queue worker's save would
    /// leave the web server's pages stale.
    fn checks(&self, config: &Config) -> Vec<Check> {
        let cache = config.section::<Cache>();
        match cache.stores.get(&cache.default) {
            Some(StoreConfig::Memory) | None => vec![Check::warning(format!(
                "CACHE_STORE={} is private to each process: a page cached by the web server stays stale \
                 when a queue worker or another instance saves. Use redis or database.",
                cache.default
            ))],
            Some(_) => Vec::new(),
        }
    }

    fn page_middleware(&self) -> MiddlewareGroup {
        MiddlewareGroup::new().with(serve::serve)
    }

    fn routes(&self, route: &mut Router, role: AppRole) {
        if role.serves_admin() {
            // The same guards as the core's admin pages, plus the module's own permission.
            route
                .prefix("/admin/response-cache")
                .middleware((
                    Authenticate,
                    require_permission(Permission::AdminAccess),
                    require_permission(MANAGE),
                    require_verified_email,
                    require_staff_two_factor,
                ))
                .group(|route| {
                    route.get("/", admin::index);
                    route.put("/", admin::update).middleware(precognitive);
                    route.delete("/", admin::destroy);
                });
        }
    }

    fn permissions(&self) -> &'static [(Permission, &'static str)] {
        &[(MANAGE, "Manage the response cache")]
    }

    /// Tells the admin sidebar (resources/js/admin/nav.ts) whether to show the module's entry.
    fn props(&self, bundle: Bundle) -> Option<serde_json::Value> {
        match bundle {
            Bundle::Admin => Some(json!({ "enabled": enabled() })),
            Bundle::Site => None,
        }
    }
}

impl SeedHooks for ResponseCache {
    /// Caches the pages' routes on the demo site, so the screen shows a working cache.
    fn showcase(&self) -> cms_kernel::modules::Task<'_> {
        Box::pin(async move {
            Rules {
                on: true,
                routes: rules::offered(),
                ..Rules::default()
            }
            .save()
            .await
        })
    }
}
