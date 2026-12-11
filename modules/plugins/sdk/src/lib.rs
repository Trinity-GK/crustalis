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

pub use bindings::cms::plugin::host::{HttpRequest, HttpResponse, Page, Site};
pub use bindings::cms::plugin::types::{Draft, Problem, Request, Response, Severity};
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

/// Published pages, posts and entries of this site (capability `content`).
pub mod content {
    use super::{Page, host};

    /// `kind` is `page`, `post` or a content type's key.
    pub fn find(kind: &str, slug: &str) -> Result<Option<Page>, String> {
        host::find_page(kind, slug)
    }

    /// The newest, up to `limit` (at most 50).
    pub fn list(kind: &str, limit: u32) -> Result<Vec<Page>, String> {
        host::list_pages(kind, limit)
    }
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
