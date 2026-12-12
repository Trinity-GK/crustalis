//! Write CMS plugins in Rust. A plugin is a type implementing [`Plugin`], exported with
//! [`export!`], built with `cargo build --release --target wasm32-unknown-unknown` and packed with
//! `laravel plugins:pack <folder> --code target/wasm32-unknown-unknown/release/<name>.wasm`.
//!
//! ```ignore
//! use cms_plugin::{Plugin, Response, Request};
//!
//! struct Hello;
//!
//! impl Plugin for Hello {
//!     fn render_block(_kind: &str, source: &str) -> Option<String> {
//!         Some(format!("<p>Hello, {}!</p>", cms_plugin::escape(source.trim())))
//!     }
//!
//!     fn handle_request(_request: Request) -> Response {
//!         Response::json(200, &serde_json::json!({ "hello": "world" }))
//!     }
//! }
//!
//! cms_plugin::export!(Hello);
//! ```
//!
//! The CMS runs the plugin in a sandbox: it has no files, network or clock of its own, only the
//! functions in this crate, each behind a capability its `plugin.json` asks for (docs/features/plugins.md).

#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub mod bindings {
    wit_bindgen::generate!({
        path: "../wit",
        world: "plugin",
        pub_export_macro: true,
        export_macro_name: "export_plugin",
        default_bindings_module: "cms_plugin::bindings",
    });
}

pub use bindings::cms::plugin::host::{HttpRequest, HttpResponse, Mail, Page, PageDraft, Recipient, Saved, Site, User};
pub use bindings::cms::plugin::types::{AdminAnswer, Draft, Problem, Request, Response, Severity};
pub use serde_json;

use bindings::cms::plugin::host;

/// What a plugin answers. Implement the parts it declares in `plugin.json`; the rest keep their
/// defaults.
pub trait Plugin {
    /// The HTML of one of its blocks from the fence's lines, or `None` for nothing. The CMS
    /// sanitizes it like page bodies, so only their tags and `cms-*` classes survive. Runs while a
    /// page renders: records, content and `fetch` aren't available, and it must be quick.
    fn render_block(kind: &str, source: &str) -> Option<String> {
        let _ = (kind, source);
        None
    }

    /// Problems in a draft, shown in the editor's Checks panel. Also quick and without I/O.
    fn content_checks(draft: &Draft) -> Vec<Problem> {
        let _ = draft;
        Vec::new()
    }

    /// Answers a request to `/plugins/<id>/…` (`routes: true`).
    fn handle_request(request: Request) -> Response {
        let _ = request;
        Response::text(404, "Not found")
    }

    /// Answers its admin screens: a `GET` to `request.path` (after `/screens`, `/` for the first)
    /// draws a screen, a `POST` from a form (its values as JSON, see [`Request::json`]) or a
    /// button redirects or says which fields aren't valid.
    fn admin_screen(request: Request) -> AdminAnswer {
        let _ = request;
        AdminAnswer::screen(&ui::Screen::new("Not found").text("This screen doesn't exist."))
    }

    /// Its card on the admin's overview, if it shows one now.
    fn dashboard_card() -> Option<ui::Screen> {
        None
    }

    /// HTML under a live page on the site, with `"section": true` in `code`; `None` shows nothing.
    /// It runs on every view, so keep it quick. The CMS sanitizes it like page bodies.
    fn page_section(page: Page) -> Option<String> {
        let _ = page;
        None
    }

    /// Hears an event it listed in `code.events`, such as `page.went_live`, from the queue after
    /// the change is saved. For a page, `data` has its `id`, `kind`, `slug`, `title`, `status`
    /// (`draft` or `published`) and whether it's `live`. Events about people, such as
    /// `contact.received`, name each person by an opaque token (`"sender": "p_…"`), never an
    /// address (docs/features/plugins.md#events-about-people).
    fn on_event(name: &str, data: serde_json::Value) {
        let _ = (name, data);
    }

    /// Runs one of its AI tools with the arguments the assistant sent.
    fn call_tool(name: &str, arguments: serde_json::Value) -> Result<serde_json::Value, String> {
        let _ = arguments;
        Err(format!("There's no tool named {name}."))
    }

    /// Runs on the `hourly` or `daily` schedule it asks for.
    fn on_schedule(name: &str) {
        let _ = name;
    }
}

/// Exports a [`Plugin`] as the plugin's code. Use it once, at the crate's root.
#[macro_export]
macro_rules! export {
    ($plugin:ident) => {
        const _: () = {
            impl $crate::bindings::Guest for $plugin {
                fn render_block(kind: String, source: String) -> Option<String> {
                    <$plugin as $crate::Plugin>::render_block(&kind, &source)
                }

                fn content_checks(draft: $crate::Draft) -> Vec<$crate::Problem> {
                    <$plugin as $crate::Plugin>::content_checks(&draft)
                }

                fn handle_request(request: $crate::Request) -> $crate::Response {
                    <$plugin as $crate::Plugin>::handle_request(request)
                }

                fn admin_screen(request: $crate::Request) -> $crate::AdminAnswer {
                    <$plugin as $crate::Plugin>::admin_screen(request)
                }

                fn dashboard_card() -> Option<String> {
                    <$plugin as $crate::Plugin>::dashboard_card().map(|card| card.to_json())
                }

                fn page_section(page: $crate::Page) -> Option<String> {
                    <$plugin as $crate::Plugin>::page_section(page)
                }

                fn on_event(name: String, data: String) {
                    let data = $crate::serde_json::from_str(&data).unwrap_or_default();
                    <$plugin as $crate::Plugin>::on_event(&name, data)
                }

                fn call_tool(name: String, arguments: String) -> Result<String, String> {
                    let arguments = $crate::serde_json::from_str(&arguments).unwrap_or_default();
                    <$plugin as $crate::Plugin>::call_tool(&name, arguments).map(|answer| answer.to_string())
                }

                fn on_schedule(name: String) {
                    <$plugin as $crate::Plugin>::on_schedule(&name)
                }
            }
        };
        $crate::bindings::export_plugin!($plugin with_types_in $crate::bindings);
    };
}

impl Response {
    /// A JSON answer.
    pub fn json(status: u16, value: &serde_json::Value) -> Self {
        Self {
            status,
            content_type: "application/json".into(),
            body: value.to_string().into_bytes(),
        }
    }

    /// A plain-text answer.
    pub fn text(status: u16, text: &str) -> Self {
        Self {
            status,
            content_type: "text/plain".into(),
            body: text.as_bytes().to_vec(),
        }
    }
}

impl Request {
    /// A query-string parameter, decoded.
    pub fn query(&self, name: &str) -> Option<String> {
        self.query.split('&').find_map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decode(key) == name).then(|| decode(value))
        })
    }

    /// The body as JSON.
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Option<T> {
        serde_json::from_slice(&self.body).ok()
    }
}

impl AdminAnswer {
    /// Draws `screen`.
    pub fn screen(screen: &ui::Screen) -> Self {
        Self::Screen(screen.to_json())
    }

    /// Goes to another of its screens (`/events`, or `""` for the first), showing `message`.
    pub fn redirect(path: &str, message: Option<&str>) -> Self {
        Self::Redirect(bindings::cms::plugin::types::Redirect {
            path: path.to_owned(),
            message: message.map(str::to_owned),
        })
    }

    /// Sends the form back with a message for each field that isn't valid, by its key.
    pub fn invalid(fields: &[(&str, &str)]) -> Self {
        Self::Invalid(
            fields
                .iter()
                .map(|(key, message)| ((*key).to_owned(), (*message).to_owned()))
                .collect(),
        )
    }
}

impl Problem {
    pub fn warning(rule: &str, message: &str, hint: &str) -> Self {
        Self {
            rule: rule.into(),
            severity: Severity::Warning,
            message: message.into(),
            hint: hint.into(),
        }
    }

    pub fn error(rule: &str, message: &str, hint: &str) -> Self {
        Self {
            severity: Severity::Error,
            ..Self::warning(rule, message, hint)
        }
    }
}

/// Writes to the CMS's log, tagged with the plugin's id.
pub mod log {
    use super::host::{Level, log};

    pub fn debug(message: &str) {
        log(Level::Debug, message);
    }

    pub fn info(message: &str) {
        log(Level::Info, message);
    }

    pub fn warning(message: &str) {
        log(Level::Warning, message);
    }

    pub fn error(message: &str) {
        log(Level::Error, message);
    }
}

/// The site the plugin runs for. Its name and address are empty while a block renders.
pub fn site() -> Site {
    host::current_site()
}

/// The time, in seconds since 1970 (UTC).
pub fn now() -> u64 {
    host::now()
}

/// The staff member using its admin screens, its card or an AI tool; `None` elsewhere.
pub fn current_user() -> Option<User> {
    host::current_user()
}

/// One of the plugin's settings on this site, as `plugin.json` declares it: text as `String`, a
/// toggle as `bool`, a number as `i64`.
pub fn setting<T: serde::de::DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_str(&host::setting(key)?).ok()
}

/// The plugin's own data on this site, as text by collection and key (capability `records`).
pub mod records {
    use super::host;

    pub fn get(collection: &str, key: &str) -> Result<Option<String>, String> {
        host::record_get(collection, key)
    }

    pub fn put(collection: &str, key: &str, value: &str) -> Result<(), String> {
        host::record_put(collection, key, value)
    }

    pub fn delete(collection: &str, key: &str) -> Result<(), String> {
        host::record_delete(collection, key)
    }

    /// Up to `limit` (at most 100) records by key, those after `after` if given.
    pub fn list(collection: &str, after: Option<&str>, limit: u32) -> Result<Vec<(String, String)>, String> {
        host::record_list(collection, after, limit)
    }
}

/// Records about one person, by user id (capability `records`). Keep anything about a person here,
/// not in [`records`]: these go into their data export and are deleted with their account.
pub mod user_records {
    use super::host;

    pub fn get(user: u64, collection: &str, key: &str) -> Result<Option<String>, String> {
        host::user_record_get(user, collection, key)
    }

    pub fn put(user: u64, collection: &str, key: &str, value: &str) -> Result<(), String> {
        host::user_record_put(user, collection, key, value)
    }

    pub fn delete(user: u64, collection: &str, key: &str) -> Result<(), String> {
        host::user_record_delete(user, collection, key)
    }

    /// Up to `limit` (at most 100) records by key, those after `after` if given.
    pub fn list(user: u64, collection: &str, after: Option<&str>, limit: u32) -> Result<Vec<(String, String)>, String> {
        host::user_record_list(user, collection, after, limit)
    }
}

/// Published pages, posts and entries of this site (capability `content`).
pub mod content {
    use super::{Page, PageDraft, Saved, host};

    /// `kind` is `page`, `post` or a content type's key.
    pub fn find(kind: &str, slug: &str) -> Result<Option<Page>, String> {
        host::find_page(kind, slug)
    }

    /// The newest, up to `limit` (at most 50).
    pub fn list(kind: &str, limit: u32) -> Result<Vec<Page>, String> {
        host::list_pages(kind, limit)
    }
    /// Creates a draft as the person using the plugin (capability `write`), by the editor's rules;
    /// a person publishes it. Only while someone acts through the plugin: a form or button on its
    /// admin screen, or an AI tool. Returns the new item's id.
    pub fn create_draft(draft: &PageDraft) -> Result<u64, String> {
        host::create_draft(draft)
    }

    /// Changes an item the same way: a draft is saved, changes to a live page wait for approval.
    pub fn update_draft(id: u64, draft: &PageDraft) -> Result<Saved, String> {
        host::update_draft(id, draft)
    }
}

/// Template email through the site's email module (capability `mail`), to the kinds of recipient
/// `plugin.json` declares in `"mail": { "to": [...] }`. Not while a block renders or a check runs,
/// and not in the plugin's own pages or page sections.
///
/// ```ignore
/// use cms_plugin::{mail, Recipient};
///
/// // Thank someone who wrote in, with the token from `contact.received`.
/// mail::send(Recipient::Person(token), "contact-thanks", &json!({ "name": name }))
///     .locale(&locale)
///     .once("thanks")
///     .go()?;
/// ```
pub mod mail {
    use super::{Mail, Recipient, host};

    /// A template email to send: [`send`], then [`Outgoing::go`].
    #[must_use = "nothing is sent until you call .go()"]
    pub struct Outgoing(Mail);

    /// An email of the template `key` to `to`, with `data` for its variables.
    pub fn send(to: Recipient, key: &str, data: &serde_json::Value) -> Outgoing {
        Outgoing(Mail {
            to,
            template: key.to_owned(),
            data: data.to_string(),
            locale: None,
            once: None,
        })
    }

    impl Outgoing {
        /// The recipient's language, such as an event's `locale`.
        pub fn locale(mut self, locale: &str) -> Self {
            self.0.locale = Some(locale.to_owned());
            self
        }

        /// Sends with the same key reach each recipient once within 30 days.
        pub fn once(mut self, key: &str) -> Self {
            self.0.once = Some(key.to_owned());
            self
        }

        /// Queues it, and returns the send's id.
        pub fn go(self) -> Result<u64, String> {
            host::send_mail(&self.0)
        }
    }

    /// The site's email templates, as key and name.
    pub fn templates() -> Result<Vec<(String, String)>, String> {
        host::list_templates()
    }

    /// The audiences marketing templates may go to, as key, label and size.
    pub fn audiences() -> Result<Vec<(String, String, u32)>, String> {
        host::list_audiences()
    }
}

/// Calls the plugin's `on_event` again in `seconds` (at most 30 days) as `later.<name>`, with `data`
/// (capability `defer`). Not in the plugin's own pages or page sections.
pub fn defer(seconds: u32, name: &str, data: &serde_json::Value) -> Result<(), String> {
    host::defer(seconds, name, &data.to_string())
}

/// An HTTPS request to one of the hosts `plugin.json` declares (capability `http`).
pub fn fetch(request: &HttpRequest) -> Result<HttpResponse, String> {
    host::fetch(request)
}

/// Escapes text for HTML.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(c),
        }
    }
    escaped
}

fn decode(text: &str) -> String {
    let hex = |byte: u8| (byte as char).to_digit(16).map(|digit| digit as u8);
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match (
            bytes[index],
            bytes.get(index + 1).copied().and_then(hex),
            bytes.get(index + 2).copied().and_then(hex),
        ) {
            (b'%', Some(high), Some(low)) => {
                decoded.push(high * 16 + low);
                index += 3;
            }
            (b'+', _, _) => {
                decoded.push(b' ');
                index += 1;
            }
            (byte, _, _) => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

/// Admin screens and overview cards, drawn by the admin with its own components. Text is always
/// shown as text, never HTML.
pub mod ui {
    use serde_json::{Map, Value, json};

    /// A screen (or card): a title and sections drawn in order.
    #[derive(Debug, Clone)]
    pub struct Screen {
        title: String,
        description: Option<String>,
        sections: Vec<Value>,
    }

    impl Screen {
        pub fn new(title: &str) -> Self {
            Self {
                title: title.to_owned(),
                description: None,
                sections: Vec::new(),
            }
        }

        /// A line under the title.
        pub fn description(mut self, text: &str) -> Self {
            self.description = Some(text.to_owned());
            self
        }

        /// A paragraph.
        pub fn text(mut self, text: &str) -> Self {
            self.sections.push(json!({ "type": "text", "text": text }));
            self
        }

        /// Figures side by side, as label and value.
        pub fn stats(mut self, items: &[(&str, String)]) -> Self {
            let items: Vec<Value> = items
                .iter()
                .map(|(label, value)| json!({ "label": label, "value": value }))
                .collect();
            self.sections.push(json!({ "type": "stats", "items": items }));
            self
        }

        /// Rows under column headings; `empty` shows instead of a table without rows.
        pub fn table(mut self, columns: &[&str], rows: Vec<Vec<String>>, empty: &str) -> Self {
            self.sections
                .push(json!({ "type": "table", "columns": columns, "rows": rows, "empty": empty }));
            self
        }

        /// A form posting its values, as a JSON object by key, to `action` (a path after
        /// `/screens`, such as `/events`). Not on cards.
        pub fn form(mut self, action: &str, submit: &str, fields: Vec<Field>) -> Self {
            let fields: Vec<Value> = fields.into_iter().map(|field| Value::Object(field.0)).collect();
            self.sections
                .push(json!({ "type": "form", "action": action, "submit": submit, "fields": fields }));
            self
        }

        /// A link to another admin page, such as `/admin/email/templates`, with `text` before it.
        pub fn link(mut self, text: &str, label: &str, href: &str) -> Self {
            self.sections
                .push(json!({ "type": "link", "text": text, "label": label, "href": href }));
            self
        }

        /// A row of buttons.
        pub fn buttons(mut self, buttons: Vec<Button>) -> Self {
            let items: Vec<Value> = buttons.into_iter().map(|button| Value::Object(button.0)).collect();
            self.sections.push(json!({ "type": "actions", "items": items }));
            self
        }

        pub fn to_json(&self) -> String {
            let mut screen = json!({ "title": self.title, "sections": self.sections });
            if let Some(description) = &self.description {
                screen["description"] = json!(description);
            }
            screen.to_string()
        }
    }

    /// A form field.
    #[derive(Debug, Clone)]
    pub struct Field(Map<String, Value>);

    impl Field {
        fn new(kind: &str, key: &str, label: &str) -> Self {
            let mut field = Map::new();
            field.insert("kind".into(), json!(kind));
            field.insert("key".into(), json!(key));
            field.insert("label".into(), json!(label));
            Self(field)
        }

        pub fn text(key: &str, label: &str) -> Self {
            Self::new("text", key, label)
        }

        pub fn long_text(key: &str, label: &str) -> Self {
            Self::new("long_text", key, label)
        }

        pub fn number(key: &str, label: &str) -> Self {
            Self::new("number", key, label)
        }

        pub fn toggle(key: &str, label: &str) -> Self {
            Self::new("toggle", key, label)
        }

        /// A date, sent as `YYYY-MM-DD`.
        pub fn date(key: &str, label: &str) -> Self {
            Self::new("date", key, label)
        }

        /// A date and time, sent as `YYYY-MM-DDTHH:MM`.
        pub fn datetime(key: &str, label: &str) -> Self {
            Self::new("datetime", key, label)
        }

        /// One of `options`, each a value and its label.
        pub fn choice(key: &str, label: &str, options: &[(&str, &str)]) -> Self {
            let mut field = Self::new("choice", key, label);
            let options: Vec<Value> = options
                .iter()
                .map(|(value, label)| json!({ "value": value, "label": label }))
                .collect();
            field.0.insert("options".into(), Value::Array(options));
            field
        }

        /// What the field holds when the form opens.
        pub fn value(mut self, value: impl Into<Value>) -> Self {
            self.0.insert("value".into(), value.into());
            self
        }

        pub fn help(mut self, text: &str) -> Self {
            self.0.insert("help".into(), json!(text));
            self
        }

        pub fn required(mut self) -> Self {
            self.0.insert("required".into(), json!(true));
            self
        }
    }

    /// A button: it posts to a path after `/screens`, or opens it.
    #[derive(Debug, Clone)]
    pub struct Button(Map<String, Value>);

    impl Button {
        /// Posts to `action`, whose answer redirects.
        pub fn post(label: &str, action: &str) -> Self {
            let mut button = Map::new();
            button.insert("label".into(), json!(label));
            button.insert("action".into(), json!(action));
            Self(button)
        }

        /// Opens another of its screens.
        pub fn link(label: &str, action: &str) -> Self {
            let mut button = Self::post(label, action);
            button.0.insert("method".into(), json!("get"));
            button
        }

        /// Asks this before posting.
        pub fn confirm(mut self, question: &str) -> Self {
            self.0.insert("confirm".into(), json!(question));
            self
        }

        /// `primary`, `neutral` or `error`.
        pub fn color(mut self, color: &str) -> Self {
            self.0.insert("color".into(), json!(color));
            self
        }
    }
}
