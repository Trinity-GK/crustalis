//! Plugin code: a WebAssembly component implementing `cms:plugin@1.1.0` (wit/plugin.wit), or 1.0.0
//! (a 1.x import is matched to the newest 1.x the CMS has), run in Wasmtime. A plugin has no files, network, clock or environment of its own; it only gets the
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

use cms_kernel::models::{Site, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::public_urls::PublicOnly;
use cms_kernel::support::{i18n, sites};
use cms_kernel::tools::explain;
use cms_module_pages::hooks::fields as page_fields;
use cms_module_pages::models::Page as PageModel;
use cms_module_pages::support::content_checks;
use cms_module_pages::support::editing;

use crate::models::PluginRecord;

wasmtime::component::bindgen!({
    path: "wit",
    world: "plugin",
    imports: { default: async },
    exports: { default: async },
});

pub use cms::plugin::host;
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
            Self::Quick => QUICK_FUEL,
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

/// The most memory one call may take.
pub const MEMORY_BYTES: usize = 64 * 1024 * 1024;
/// The most elements a call's tables may hold together.
pub const TABLE_ELEMENTS: usize = 100_000;
const RECORD_BYTES: usize = 64 * 1024;
/// The most records a plugin keeps on one site.
pub const MOST_RECORDS: u64 = 100_000;
const RESPONSE_BYTES: usize = 1024 * 1024;

/// The engine every plugin runs in, with fuel metering on.
pub fn engine() -> &'static Engine {
    &ENGINE
}

/// What one call's instances may take: memory, tables and how many of each.
pub fn limits() -> StoreLimits {
    StoreLimitsBuilder::new()
        .memory_size(MEMORY_BYTES)
        .instances(20)
        .tables(20)
        // A table's elements live outside `memory_size`: without a cap, one `table.grow` could take
        // the server's memory.
        .table_elements(TABLE_ELEMENTS)
        .memories(2)
        .build()
}

/// The fuel a quick call (a block or a draft check) gets.
pub const QUICK_FUEL: u64 = 50_000_000;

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

/// Compiles `plugin.wasm`, refusing anything that isn't a component of `cms:plugin@1.x` or
/// that imports more than it offers.
pub fn compile(bytes: &[u8]) -> Result<Code, String> {
    let component =
        Component::new(&ENGINE, bytes).map_err(|_| "plugin.wasm isn't a WebAssembly component.".to_owned())?;
    let pre = LINKER
        .instantiate_pre(&component)
        .map_err(|error| format!("plugin.wasm doesn't fit the CMS plugin interface (cms:plugin@1.x): {error}"))?;
    PluginPre::new(pre)
        .map(Code)
        .map_err(|error| format!("plugin.wasm doesn't fit the CMS plugin interface (cms:plugin@1.x): {error}"))
}

/// Who a call runs for: the plugin, its approvals and its settings on the current site.
#[derive(Debug, Clone)]
pub struct Caller {
    pub plugin_id: u64,
    pub key: String,
    pub capabilities: Vec<String>,
    pub hosts: Vec<String>,
    /// The kinds of recipient its email may go to.
    pub recipients: Vec<String>,
    /// The settings on the current site, as JSON.
    pub settings: Vec<(String, Value)>,
}

/// Who is behind a call: nobody (the site, the schedule, an event), a staff member looking at the
/// plugin's screen or card, or one acting through it (sending a form, pressing a button, an AI tool).
/// Only someone acting lets the plugin write content, as them.
pub enum Who {
    Nobody,
    /// Anyone on the site: a request to the plugin's routes, or a section under a page.
    Visitor,
    Viewing(host::User),
    Acting(host::User),
}

/// The state of one call.
pub struct State {
    caller: Arc<Caller>,
    site: u64,
    /// The staff member, on admin screens, cards and AI tools.
    user: Option<host::User>,
    /// Whether that staff member is acting, so the plugin may write as them.
    acting: bool,
    /// Whether anyone on the site set this call off, so it may not send email or put calls off.
    visitor: bool,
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

    /// Like [`State::may`], for sending email and putting calls off, which no visitor may set off.
    fn may_send(&self, capability: &str) -> Result<(), String> {
        self.may(capability)?;
        match self.visitor {
            true => Err(format!(
                "{capability} isn't available in the plugin's pages or page sections, which anyone can call."
            )),
            false => Ok(()),
        }
    }

    /// Like [`State::may_send`], for actually sending: not while staff only look at a screen or a
    /// card, which a link from another site can open in their browser.
    fn may_act(&self, capability: &str) -> Result<(), String> {
        self.may_send(capability)?;
        match self.user.is_some() && !self.acting {
            true => Err(format!(
                "{capability} isn't available while a screen or card is only shown: send it from a form or a button."
            )),
            false => Ok(()),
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
    fn store(&self, caller: &Arc<Caller>, budget: Budget, who: Who) -> Option<Store<State>> {
        let visitor = matches!(who, Who::Visitor);
        let (user, acting) = match who {
            Who::Nobody | Who::Visitor => (None, false),
            Who::Viewing(user) => (Some(user), false),
            Who::Acting(user) => (Some(user), true),
        };
        let state = State {
            caller: caller.clone(),
            site: sites::current_id(),
            user,
            acting,
            visitor,
            quick: budget == Budget::Quick,
            limits: limits(),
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
        who: Who,
        what: &str,
        call: impl AsyncFnOnce(&Plugin, &mut Store<State>) -> wasmtime::Result<T>,
    ) -> Option<T> {
        let mut store = self.store(caller, budget, who)?;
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
        let mut store = self.store(caller, Budget::Quick, Who::Nobody)?;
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
        self.run(
            caller,
            Budget::Request,
            Who::Visitor,
            "request",
            async |plugin, store| plugin.call_handle_request(store, &request).await,
        )
        .await
    }

    pub async fn call_tool(
        &self,
        caller: &Arc<Caller>,
        user: host::User,
        name: &str,
        arguments: &str,
    ) -> Option<Result<String, String>> {
        self.run(
            caller,
            Budget::Request,
            Who::Acting(user),
            "tool",
            async |plugin, store| plugin.call_call_tool(store, name, arguments).await,
        )
        .await
    }

    pub async fn on_schedule(&self, caller: &Arc<Caller>, name: &str) {
        self.run(
            caller,
            Budget::Background,
            Who::Nobody,
            "schedule",
            async |plugin, store| plugin.call_on_schedule(store, name).await,
        )
        .await;
    }

    pub async fn on_event(&self, caller: &Arc<Caller>, name: &str, data: &str) {
        self.run(caller, Budget::Request, Who::Nobody, "event", async |plugin, store| {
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
        // Showing a screen only reads; sending its form or pressing its button is acting.
        let who = match request.method.as_str() {
            "GET" | "HEAD" => Who::Viewing(user),
            _ => Who::Acting(user),
        };
        self.run(caller, Budget::Request, who, "admin screen", async |plugin, store| {
            plugin.call_admin_screen(store, &request).await
        })
        .await
    }

    /// The plugin's section under `page`, as it sent it.
    pub async fn page_section(&self, caller: &Arc<Caller>, page: PageModel) -> Option<String> {
        let page = describe(sites::current_id(), &caller.key, page).await;
        self.run(
            caller,
            Budget::Card,
            Who::Visitor,
            "page section",
            async |plugin, store| plugin.call_page_section(store, &page).await,
        )
        .await
        .flatten()
    }

    pub async fn dashboard_card(&self, caller: &Arc<Caller>, user: host::User) -> Option<String> {
        self.run(
            caller,
            Budget::Card,
            Who::Viewing(user),
            "card",
            async |plugin, store| plugin.call_dashboard_card(store).await,
        )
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
        // Asked first, so a plugin without records can't learn which users exist.
        self.may("records")?;
        self.get(person(user).await?, &collection, &key).await
    }

    async fn user_record_put(
        &mut self,
        user: u64,
        collection: String,
        key: String,
        value: String,
    ) -> Result<(), String> {
        self.may("records")?;
        self.put(person(user).await?, &collection, &key, &value).await
    }

    async fn user_record_delete(&mut self, user: u64, collection: String, key: String) -> Result<(), String> {
        self.may("records")?;
        self.forget(person(user).await?, &collection, &key).await
    }

    async fn user_record_list(
        &mut self,
        user: u64,
        collection: String,
        after: Option<String>,
        limit: u32,
    ) -> Result<Vec<(String, String)>, String> {
        self.may("records")?;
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
        let page = PageModel::live()
            .filter(PageModel::content_type.eq(&kind) & PageModel::slug.eq(&slug))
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
        let pages = PageModel::live()
            .filter(PageModel::content_type.eq(&kind))
            .order_by(PageModel::published_at.desc())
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
    async fn create_draft(&mut self, draft: host::PageDraft) -> Result<u64, String> {
        let user = self.author().await?;
        let kind = cms_module_pages::support::content_types::find(&draft.kind)
            .ok_or_else(|| format!("There's no content type `{}`.", draft.kind))?;
        let mut input = written(&draft)?;
        input.insert("status".into(), "draft".into());
        let changes = changes(input)?;
        let page = editing::create(&user, kind, changes)
            .await
            .map_err(|error| explain(&error))?;
        self.audit(&user, &page, "Created the draft").await;
        Ok(page.id)
    }

    async fn send_mail(&mut self, mail: host::Mail) -> Result<u64, String> {
        self.may_act("mail")?;
        crate::mail::send(&self.caller, self.site, mail).await
    }

    async fn list_templates(&mut self) -> Result<Vec<(String, String)>, String> {
        self.may_send("mail")?;
        crate::mail::templates().await
    }

    async fn list_audiences(&mut self) -> Result<Vec<(String, String, u32)>, String> {
        self.may_send("mail")?;
        crate::mail::audiences().await
    }

    async fn defer(&mut self, seconds: u32, name: String, data: String) -> Result<(), String> {
        self.may_act("defer")?;
        crate::deferred::defer(&self.caller, self.site, seconds, &name, &data).await
    }

    async fn update_draft(&mut self, id: u64, draft: host::PageDraft) -> Result<host::Saved, String> {
        let user = self.author().await?;
        let mut page = PageModel::on_site()
            .filter(PageModel::deleted_at.is_null())
            .find(id)
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "There's no such item on this site.".to_owned())?;

        // Starts from what's saved, so only what the plugin sends changes.
        let kind = cms_module_pages::support::content_types::of(&page);
        let mut input = serde_json::json!({
            "status": page.status,
            "published_at": page.published_at,
            "seo_title": page.seo_title,
            "seo_description": page.seo_description,
            "seo_image_id": page.seo_image_id,
            "noindex": page.noindex,
            "parent_id": page.parent_id,
            "tags": page.tags().get().await.map_err(|error| error.to_string())?
                .into_iter().map(|tag| tag.name).collect::<Vec<_>>(),
        })
        .as_object()
        .cloned()
        .unwrap_or_default();
        if kind.key != cms_module_pages::support::content_types::PAGE.key && draft.fields.is_none() {
            let fields: serde_json::Map<String, Value> = kind.values(&page).into_iter().collect();
            input.insert("fields".into(), Value::Object(fields));
        }
        input.extend(written(&draft)?);
        let changes = changes(input)?;
        let saved = editing::update_for_review(&user, &mut page, changes, None)
            .await
            .map_err(|error| explain(&error))?;
        Ok(match saved {
            editing::Saved::Saved => {
                self.audit(&user, &page, "Saved the draft").await;
                host::Saved::Saved
            }
            editing::Saved::Proposed => {
                self.audit(&user, &page, "Sent changes for approval to").await;
                host::Saved::WaitingForApproval
            }
        })
    }
}

/// Writing content: as the staff member acting through the plugin, by the editor's rules.
impl State {
    async fn author(&self) -> Result<User, String> {
        self.may("write")?;
        let user = match (&self.user, self.acting) {
            (Some(user), true) => user.id,
            _ => {
                return Err(
                    "A plugin can only write while someone uses it: when they send its admin screen's \
                            form or press its button, or through its AI tools."
                        .into(),
                );
            }
        };
        User::find(user)
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "The person using the plugin no longer exists.".to_owned())
    }

    /// Says in the audit log that the plugin did it, next to the editor's own entry.
    async fn audit(&self, user: &User, page: &PageModel, what: &str) {
        Entry::new(
            "plugin.wrote",
            format!("{} (plugin {}): {what} “{}”", user.name, self.caller.key, page.title),
        )
        .by(user.id)
        .on("page", page.id)
        .with(serde_json::json!({ "plugin": self.caller.key }))
        .record()
        .await;
    }
}

/// What the plugin sent, as the editor's input.
fn written(draft: &host::PageDraft) -> Result<serde_json::Map<String, Value>, String> {
    let mut input = serde_json::Map::new();
    input.insert("title".into(), draft.title.clone().into());
    input.insert("slug".into(), draft.slug.clone().into());
    input.insert("excerpt".into(), draft.excerpt.clone().into());
    input.insert("body".into(), draft.body.clone().into());
    if let Some(fields) = &draft.fields {
        let fields: Value =
            serde_json::from_str(fields).map_err(|error| format!("`fields` isn't a JSON object: {error}"))?;
        if !fields.is_object() {
            return Err("`fields` isn't a JSON object.".into());
        }
        input.insert("fields".into(), fields);
    }
    if let Some(tags) = &draft.tags {
        input.insert("tags".into(), tags.clone().into());
    }
    Ok(input)
}

fn changes(input: serde_json::Map<String, Value>) -> Result<editing::Changes, String> {
    serde_json::from_value(Value::Object(input)).map_err(|error| format!("That doesn't fit: {error}."))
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
            // What visitors send can be kept, so the plugin's records on a site are capped.
            None if self.record_count().await? >= MOST_RECORDS => {
                return Err(format!(
                    "The plugin keeps the most records it may on this site ({MOST_RECORDS}). Delete some first."
                ));
            }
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

    async fn record_count(&self) -> Result<u64, String> {
        PluginRecord::query()
            .filter(PluginRecord::plugin_id.eq(self.caller.plugin_id) & PluginRecord::site_id.eq(self.site))
            .count()
            .await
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

async fn describe(site: u64, plugin: &str, page: PageModel) -> host::Page {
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
