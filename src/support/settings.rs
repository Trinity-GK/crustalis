//! Site settings that admins edit in the admin panel, stored as key/value rows in `settings`.

use std::sync::Arc;

use laravel::db::{self, values};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::support::sites;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[derive(TS)]
#[ts(export)]
pub struct SiteSettings {
    pub site_name: String,
    pub tagline: String,
    pub contact_email: String,
    pub footer_text: String,
    /// The font for body text and headings: an alias from `vite.config.ts`'s `fonts`, or `system`.
    pub body_font: String,
    pub heading_font: String,
    /// Count page views (see `support::analytics`).
    pub analytics: bool,
    /// Refuse to publish while the content checks find errors, rather than asking (see
    /// `support::content_checks`).
    pub block_publishing_with_errors: bool,
}

impl Default for SiteSettings {
    fn default() -> Self {
        Self {
            site_name: laravel::config().app.name.clone(),
            tagline: "Fast, secure publishing on Rust and Vue.".to_owned(),
            contact_email: String::new(),
            footer_text: String::new(),
            body_font: "inter".to_owned(),
            heading_font: "lora".to_owned(),
            analytics: true,
            block_publishing_with_errors: false,
        }
    }
}

#[derive(laravel::db::FromRow)]
struct Row {
    key: String,
    value: String,
}

/// The current site's settings rows: every read of `settings` starts here.
pub fn on_site() -> db::Builder {
    db::table("settings").filter(db::col("site_id").eq(sites::current_id() as i64))
}

/// Stores one setting of the current site.
pub async fn put(key: &str, value: &str) -> laravel::Result<()> {
    db::table("settings")
        .upsert(
            values! { site_id: sites::current_id() as i64, key: key, value: value, updated_at: laravel::now().timestamp() },
            ["site_id", "key"],
            ["value", "updated_at"],
        )
        .await?;

    Ok(())
}

/// The current settings, read once per request.
#[laravel::once]
pub async fn current() -> laravel::Result<Arc<SiteSettings>> {
    let rows: Vec<Row> = on_site().get().await?;
    let mut settings = SiteSettings::default();

    for row in rows {
        match row.key.as_str() {
            "site_name" => settings.site_name = row.value,
            "tagline" => settings.tagline = row.value,
            "contact_email" => settings.contact_email = row.value,
            "footer_text" => settings.footer_text = row.value,
            "body_font" => settings.body_font = row.value,
            "heading_font" => settings.heading_font = row.value,
            "analytics" => settings.analytics = row.value != "0",
            "block_publishing_with_errors" => settings.block_publishing_with_errors = row.value == "1",
            _ => {}
        }
    }

    Ok(Arc::new(settings))
}

pub async fn save(settings: &SiteSettings) -> laravel::Result<()> {
    let flag = |on: bool| if on { "1".to_owned() } else { "0".to_owned() };
    let analytics = flag(settings.analytics);
    let block_publishing = flag(settings.block_publishing_with_errors);

    for (key, value) in [
        ("site_name", &settings.site_name),
        ("tagline", &settings.tagline),
        ("contact_email", &settings.contact_email),
        ("footer_text", &settings.footer_text),
        ("body_font", &settings.body_font),
        ("heading_font", &settings.heading_font),
        ("analytics", &analytics),
        ("block_publishing_with_errors", &block_publishing),
    ] {
        put(key, value).await?;
    }

    Ok(())
}
