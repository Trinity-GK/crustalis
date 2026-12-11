//! Plugin code: a WebAssembly component implementing `cms:plugin@1.0.0` (wit/plugin.wit), run in
//! Wasmtime. A plugin has no files, network, clock or environment of its own; it only gets the
//! host functions below, each behind a capability the admin approved. Every call gets a fresh
//! instance with a fuel budget and a memory cap, so one call can't leak into the next, loop
//! forever or take the server's memory, and a failing call is logged and treated as no answer.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use laravel::http::client::reqwest;
use laravel::model::{create, update};
use serde_json::Value;
use wasmtime::component::{Component, HasSelf, Linker};
use wasmtime::{Engine, Store, StoreLimits, StoreLimitsBuilder};

use cms_kernel::models::{self, Site, User};
use cms_kernel::modules::page_fields;
use cms_kernel::support::public_urls::PublicOnly;
use cms_kernel::support::{content_checks, i18n, sites};

use crate::models::PluginRecord;

wasmtime::component::bindgen!({
    path: "wit",
    world: "plugin",
    imports: { default: async },
    exports: { default: async },
});

use cms::plugin::host;
pub use cms::plugin::types;

/// What a call may spend. Fuel is roughly one unit per WebAssembly instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Budget {
    /// Rendering a block or checking a draft, inside a page render: no I/O, a few milliseconds.
    Quick,
    /// A request to the plugin's routes or an AI tool.
    Request,
    /// A scheduled run on the worker.
    Background,
    /// An overview card, one of several on a page.
    Card,
}

impl Budget {
    fn fuel(self) -> u64 {
        match self {
            Self::Quick => 50_000_000,
            Self::Request => 2_000_000_000,
            Self::Background => 10_000_000_000,
            Self::Card => 200_000_000,
        }
    }

    fn time(self) -> Duration {
        match self {
            Self::Quick => Duration::from_secs(1),
            Self::Request => Duration::from_secs(5),
            Self::Background => Duration::from_secs(60),
            Self::Card => Duration::from_secs(2),
        }
    }
}

const MEMORY_BYTES: usize = 64 * 1024 * 1024;
const RECORD_BYTES: usize = 64 * 1024;
const RESPONSE_BYTES: usize = 1024 * 1024;

static ENGINE: LazyLock<Engine> = LazyLock::new(|| {
    let mut config = wasmtime::Config::new();
    config.consume_fuel(true);
    Engine::new(&config).expect("the WebAssembly engine starts")
});

static LINKER: LazyLock<Linker<State>> = LazyLock::new(|| {
    let mut linker = Linker::new(&ENGINE);
    Plugin::add_to_linker::<_, HasSelf<_>>(&mut linker, |state| state).expect("the plugin interface links");
    linker
});

/// A plugin's code, compiled and checked against the interface, ready to instantiate.
#[derive(Clone)]
pub struct Code(PluginPre<State>);

impl std::fmt::Debug for Code {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Code")
    }
}

/// Compiles `plugin.wasm`, refusing anything that isn't a component of `cms:plugin@1.0.0` or
/// that imports more than it offers.
pub fn compile(bytes: &[u8]) -> Result<Code, String> {
    let component =
        Component::new(&ENGINE, bytes).map_err(|_| "plugin.wasm isn't a WebAssembly component.".to_owned())?;
    let pre = LINKER
        .instantiate_pre(&component)
        .map_err(|error| format!("plugin.wasm doesn't fit the CMS plugin interface (cms:plugin@1.0.0): {error}"))?;
    PluginPre::new(pre)
        .map(Code)
        .map_err(|error| format!("plugin.wasm doesn't fit the CMS plugin interface (cms:plugin@1.0.0): {error}"))
}

/// Who a call runs for: the plugin, its approvals and its settings on the current site.
#[derive(Debug, Clone)]
pub struct Caller {
    pub plugin_id: u64,
    pub key: String,
    pub capabilities: Vec<String>,
    pub hosts: Vec<String>,
    /// The settings on the current site, as JSON.
    pub settings: Vec<(String, Value)>,
}

/// The state of one call.
pub struct State {
    caller: Arc<Caller>,
    site: u64,
    /// The staff member, on admin screens, cards and AI tools.
    user: Option<host::User>,
    /// While a block renders or a check runs, only the host functions that need no I/O answer.
    quick: bool,
    limits: StoreLimits,
}

impl State {
    fn may(&self, capability: &str) -> Result<(), String> {
        if self.quick {
            return Err(
                "Only log, current-site, now and setting are available while rendering a block or checking a draft."
                    .into(),
            );
        }
        if self.caller.capabilities.iter().any(|own| own == capability) {
            Ok(())
        } else {
            Err(format!("The plugin wasn't given the {capability} capability."))
        }
    }
}

/// Who's using the plugin, on its admin screens, its card and AI tools.
pub fn user(user: &cms_kernel::models::User) -> host::User {
    host::User {
        id: user.id,
        name: user.name.clone(),
    }
}

impl Code {
    fn store(&self, caller: &Arc<Caller>, budget: Budget, user: Option<host::User>) -> Option<Store<State>> {
        let state = State {
            caller: caller.clone(),
            site: sites::current_id(),
            user,
            quick: budget == Budget::Quick,
            limits: StoreLimitsBuilder::new()
                .memory_size(MEMORY_BYTES)
                .instances(20)
                .tables(20)
                .memories(10)
                .build(),
        };
        let mut store = Store::new(&ENGINE, state);
        store.limiter(|state| &mut state.limits);
        store.set_fuel(budget.fuel()).ok()?;
        if budget != Budget::Quick {
            // Hands the thread back every so often, so a long call doesn't hold up other requests
            // and its time limit can stop it.
            store.fuel_async_yield_interval(Some(10_000_000)).ok()?;
        }
        Some(store)
    }

    /// Runs `call` on a fresh instance within `budget`; `None` when the plugin failed, ran out of
    /// fuel, memory or time, or doesn't answer.
    async fn run<T>(
        &self,
        caller: &Arc<Caller>,
        budget: Budget,
        user: Option<host::User>,
        what: &str,
        call: impl AsyncFnOnce(&Plugin, &mut Store<State>) -> wasmtime::Result<T>,
    ) -> Option<T> {
        let mut store = self.store(caller, budget, user)?;
        let outcome = tokio::time::timeout(budget.time(), async {
            let plugin = self.0.instantiate_async(&mut store).await?;
            call(&plugin, &mut store).await
        })
        .await;
        match outcome {
            Ok(Ok(value)) => Some(value),
            Ok(Err(error)) => {
                tracing::warn!(plugin = caller.key, %error, "plugin {what} failed");
                None
            }
            Err(_) => {
                tracing::warn!(plugin = caller.key, "plugin {what} ran out of time");
                None
            }
        }
    }

    /// The same, for code that can't wait: a quick call never waits on I/O, so polling it until
    /// it's done never blocks.
    fn run_now<T>(
        &self,
        caller: &Arc<Caller>,
        what: &str,
        call: impl AsyncFnOnce(&Plugin, &mut Store<State>) -> wasmtime::Result<T>,
    ) -> Option<T> {
        let mut store = self.store(caller, Budget::Quick, None)?;
        let future = async {
            let plugin = self.0.instantiate_async(&mut store).await?;
            call(&plugin, &mut store).await
        };
        let mut future = std::pin::pin!(future);
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        let started = std::time::Instant::now();
        let outcome = loop {
            if let std::task::Poll::Ready(outcome) = future.as_mut().poll(&mut context) {
                break outcome;
            }
            if started.elapsed() > Budget::Quick.time() {
                tracing::warn!(plugin = caller.key, "plugin {what} ran out of time");
                return None;
            }
        };
        outcome
            .inspect_err(|error| tracing::warn!(plugin = caller.key, %error, "plugin {what} failed"))
            .ok()
    }

    pub fn render_block(&self, caller: &Arc<Caller>, kind: &str, source: &str) -> Option<String> {
        self.run_now(caller, "block", async |plugin, store| {
            plugin.call_render_block(store, kind, source).await
        })
        .flatten()
    }

    pub fn content_checks(
        &self,
        caller: &Arc<Caller>,
        content: &content_checks::Content,
    ) -> Vec<content_checks::Problem> {
        let draft = types::Draft {
            title: content.draft.title.clone(),
            body: content.draft.body.clone(),
            html: content.html.root_element().html(),
            excerpt: content.draft.excerpt.clone(),
            seo_title: content.draft.seo_title.clone(),
            seo_description: content.draft.seo_description.clone(),
        };
        let problems = self
            .run_now(caller, "check", async |plugin, store| {
                plugin.call_content_checks(store, &draft).await
            })
            .unwrap_or_default();
        problems
            .into_iter()
            .take(20)
            .map(|problem| {
                let rule = format!("{}.{}", caller.key, problem.rule);
                match problem.severity {
                    types::Severity::Error => content_checks::Problem::error(&rule, &problem.message, &problem.hint),
                    types::Severity::Warning => {
                        content_checks::Problem::warning(&rule, &problem.message, &problem.hint)
                    }
                }
            })
            .collect()
    }

    pub async fn handle_request(&self, caller: &Arc<Caller>, request: types::Request) -> Option<types::Response> {
        self.run(caller, Budget::Request, None, "request", async |plugin, store| {
            plugin.call_handle_request(store, &request).await
        })
        .await
    }

    pub async fn call_tool(
        &self,
        caller: &Arc<Caller>,
        user: host::User,
        name: &str,
        arguments: &str,
    ) -> Option<Result<String, String>> {
        self.run(caller, Budget::Request, Some(user), "tool", async |plugin, store| {
            plugin.call_call_tool(store, name, arguments).await
        })
        .await
    }

    pub async fn on_schedule(&self, caller: &Arc<Caller>, name: &str) {
        self.run(caller, Budget::Background, None, "schedule", async |plugin, store| {
            plugin.call_on_schedule(store, name).await
        })
        .await;
    }

    pub async fn on_event(&self, caller: &Arc<Caller>, name: &str, data: &str) {
        self.run(caller, Budget::Request, None, "event", async |plugin, store| {
            plugin.call_on_event(store, name, data).await
        })
        .await;
    }

    pub async fn admin_screen(
        &self,
        caller: &Arc<Caller>,
        user: host::User,
        request: types::Request,
    ) -> Option<types::AdminAnswer> {
        self.run(
            caller,
            Budget::Request,
            Some(user),
            "admin screen",
            async |plugin, store| plugin.call_admin_screen(store, &request).await,
        )
        .await
    }

    /// The plugin's section under `page`, as it sent it.
    pub async fn page_section(&self, caller: &Arc<Caller>, page: models::Page) -> Option<String> {
        let page = describe(sites::current_id(), &caller.key, page).await;
        self.run(caller, Budget::Card, None, "page section", async |plugin, store| {
            plugin.call_page_section(store, &page).await
        })
        .await
        .flatten()
    }

    pub async fn dashboard_card(&self, caller: &Arc<Caller>, user: host::User) -> Option<String> {
        self.run(caller, Budget::Card, Some(user), "card", async |plugin, store| {
            plugin.call_dashboard_card(store).await
        })
        .await
        .flatten()
    }
}

impl types::Host for State {}

impl host::Host for State {
    async fn log(&mut self, level: host::Level, message: String) {
        let message: String = message.chars().take(2000).collect();
        let plugin = self.caller.key.as_str();
        match level {
            host::Level::Debug => tracing::debug!(plugin, "{message}"),
            host::Level::Info => tracing::info!(plugin, "{message}"),
            host::Level::Warning => tracing::warn!(plugin, "{message}"),
            host::Level::Error => tracing::error!(plugin, "{message}"),
        }
    }

    async fn current_site(&mut self) -> host::Site {
        let (name, url) = match self.quick {
            // No database while rendering: the name and address come from the cached site list.
            true => (String::new(), String::new()),
            false => (
                Site::find(self.site)
                    .await
                    .ok()
                    .flatten()
                    .map(|site| site.name)
                    .unwrap_or_default(),
                sites::url_of(self.site).await.unwrap_or_default(),
            ),
        };
        host::Site {
            id: self.site,
            name,
            url,
            locale: i18n::current(),
        }
    }

    async fn now(&mut self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs())
    }

    async fn current_user(&mut self) -> Option<host::User> {
        self.user.clone()
    }

    async fn setting(&mut self, key: String) -> Option<String> {
        self.caller
            .settings
            .iter()
            .find(|(own, _)| *own == key)
            .map(|(_, value)| value.to_string())
    }

    async fn record_get(&mut self, collection: String, key: String) -> Result<Option<String>, String> {
        self.get(0, &collection, &key).await
    }

    async fn record_put(&mut self, collection: String, key: String, value: String) -> Result<(), String> {
        self.put(0, &collection, &key, &value).await
    }

    async fn record_delete(&mut self, collection: String, key: String) -> Result<(), String> {
        self.forget(0, &collection, &key).await
    }

    async fn record_list(
        &mut self,
        collection: String,
        after: Option<String>,
        limit: u32,
    ) -> Result<Vec<(String, String)>, String> {
        self.list(0, &collection, after.as_deref(), limit).await
    }

    async fn user_record_get(&mut self, user: u64, collection: String, key: String) -> Result<Option<String>, String> {
        self.get(person(user).await?, &collection, &key).await
    }

    async fn user_record_put(
        &mut self,
        user: u64,
        collection: String,
        key: String,
        value: String,
    ) -> Result<(), String> {
        self.put(person(user).await?, &collection, &key, &value).await
    }

    async fn user_record_delete(&mut self, user: u64, collection: String, key: String) -> Result<(), String> {
        self.forget(person(user).await?, &collection, &key).await
    }

    async fn user_record_list(
        &mut self,
        user: u64,
        collection: String,
        after: Option<String>,
        limit: u32,
    ) -> Result<Vec<(String, String)>, String> {
        self.list(person(user).await?, &collection, after.as_deref(), limit)
            .await
    }

    async fn fetch(&mut self, request: host::HttpRequest) -> Result<host::HttpResponse, String> {
        self.may("http")?;
        let url = url::Url::parse(&request.url).map_err(|_| "That isn't an address.".to_owned())?;
        let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
        if url.scheme() != "https" || !self.caller.hosts.contains(&host) {
            return Err(format!("{host} isn't a host the plugin may reach over HTTPS."));
        }
        cms_kernel::support::public_urls::check_host(&url).map_err(str::to_owned)?;
        let method = reqwest::Method::from_bytes(request.method.to_ascii_uppercase().as_bytes())
            .map_err(|_| "That isn't an HTTP method.".to_owned())?;

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .dns_resolver(Arc::new(PublicOnly))
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|error| error.to_string())?;
        let mut outgoing = client
            .request(method, url)
            .header("user-agent", format!("CMS plugin {}", self.caller.key));
        for (name, value) in &request.headers {
            if !matches!(
                name.to_ascii_lowercase().as_str(),
                "host" | "cookie" | "user-agent" | "content-length"
            ) {
                outgoing = outgoing.header(name, value);
            }
        }
        let mut response = outgoing
            .body(request.body)
            .send()
            .await
            .map_err(|error| error.to_string())?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| Some((name.to_string(), value.to_str().ok()?.to_owned())))
            .collect();
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
            body.extend_from_slice(&chunk);
            if body.len() > RESPONSE_BYTES {
                return Err("The response is larger than 1 MB.".into());
            }
        }
        Ok(host::HttpResponse { status, headers, body })
    }

    async fn find_page(&mut self, kind: String, slug: String) -> Result<Option<host::Page>, String> {
        self.may("content")?;
        let page = models::Page::live()
            .filter(models::Page::content_type.eq(&kind) & models::Page::slug.eq(&slug))
            .first()
            .await
            .map_err(|error| error.to_string())?;
        Ok(match page {
            Some(page) => Some(describe(self.site, &self.caller.key, page).await),
            None => None,
        })
    }

    async fn list_pages(&mut self, kind: String, limit: u32) -> Result<Vec<host::Page>, String> {
        self.may("content")?;
        let pages = models::Page::live()
            .filter(models::Page::content_type.eq(&kind))
            .order_by(models::Page::published_at.desc())
            .limit(limit.clamp(1, 50) as u64)
            .get()
            .await
            .map_err(|error| error.to_string())?;
        let mut described = Vec::with_capacity(pages.len());
        for page in pages {
            described.push(describe(self.site, &self.caller.key, page).await);
        }
        Ok(described)
    }
}

/// The plugin's records on the current site: about `user`, or site-wide with 0.
impl State {
    fn records(&self, user: u64, collection: &str) -> laravel::db::Builder<PluginRecord> {
        PluginRecord::query().filter(
            PluginRecord::plugin_id.eq(self.caller.plugin_id)
                & PluginRecord::site_id.eq(self.site)
                & PluginRecord::user_id.eq(user)
                & PluginRecord::collection.eq(collection),
        )
    }

    async fn record(&self, user: u64, collection: &str, key: &str) -> Result<Option<PluginRecord>, String> {
        self.records(user, collection)
            .filter(PluginRecord::key.eq(key))
            .first()
            .await
            .map_err(|error| error.to_string())
    }

    async fn get(&self, user: u64, collection: &str, key: &str) -> Result<Option<String>, String> {
        self.may("records")?;
        Ok(self.record(user, collection, key).await?.map(|row| row.value))
    }

    async fn put(&self, user: u64, collection: &str, key: &str, value: &str) -> Result<(), String> {
        self.may("records")?;
        check_name(collection, 64)?;
        check_name(key, 200)?;
        if value.len() > RECORD_BYTES {
            return Err("A record's value can be at most 64 KB.".into());
        }
        match self.record(user, collection, key).await? {
            Some(mut row) => update!(row { value: value }).await.map(|_| ()),
            None => create!(PluginRecord {
                plugin_id: self.caller.plugin_id,
                site_id: self.site,
                user_id: user,
                collection: collection,
                key: key,
                value: value,
            })
            .await
            .map(|_| ()),
        }
        .map_err(|error| error.to_string())
    }

    async fn forget(&self, user: u64, collection: &str, key: &str) -> Result<(), String> {
        self.may("records")?;
        self.records(user, collection)
            .filter(PluginRecord::key.eq(key))
            .delete()
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    }

    async fn list(
        &self,
        user: u64,
        collection: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<Vec<(String, String)>, String> {
        self.may("records")?;
        let mut query = self.records(user, collection);
        if let Some(after) = after {
            query = query.filter(PluginRecord::key.gt(after));
        }
        let rows = query
            .order_by(PluginRecord::key)
            .limit(limit.clamp(1, 100) as u64)
            .get()
            .await
            .map_err(|error| error.to_string())?;
        Ok(rows.into_iter().map(|row| (row.key, row.value)).collect())
    }
}

/// `user` when it is someone with an account, so records never pile up about nobody.
async fn person(user: u64) -> Result<u64, String> {
    match User::find(user).await {
        Ok(Some(_)) if user != 0 => Ok(user),
        Ok(_) => Err(format!("There is no user {user}.")),
        Err(error) => Err(error.to_string()),
    }
}

fn check_name(name: &str, most: usize) -> Result<(), String> {
    if name.is_empty() || name.len() > most {
        return Err(format!("Collections and keys are 1 to {most} bytes."));
    }
    Ok(())
}

async fn describe(site: u64, plugin: &str, page: models::Page) -> host::Page {
    let locale = i18n::current();
    let base = sites::url_of(site).await.unwrap_or_default();
    let plugin_fields = match page_fields::of(page.id, plugin).await {
        Ok(fields) => serde_json::Value::Object(fields.json()).to_string(),
        Err(_) => "{}".into(),
    };
    host::Page {
        id: page.id,
        url: format!("{base}{}", page.url_in(&locale, page.address())),
        kind: page.content_type.clone(),
        slug: page.slug.clone(),
        title: page.title.clone(),
        locale,
        published_at: page.published_at.map(|at| at.to_string()).unwrap_or_default(),
        body: page.body.clone(),
        fields: page.fields.clone().unwrap_or_else(|| "{}".into()),
        plugin_fields,
    }
}
