//! What staff set under Admin → Settings → API, per site: whether the API may write and to what,
//! who may make write tokens, and how long they last. Kept in `settings` under `api.`, so it
//! follows the site.

use std::collections::BTreeMap;

use laravel::db;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::role::SUPER_ROLE;
use cms_kernel::support::settings;

const PREFIX: &str = "api.";

/// The longest a write token may last, in days, unless staff choose less.
pub const MAX_DAYS: i64 = 90;
/// How many tokens a person may have on a site, unless staff choose otherwise.
pub const MAX_TOKENS: i64 = 10;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "camelCase")]
pub struct ApiSettings {
    /// Whether the API may write at all. Off by default; turning it off stops every write at once
    /// and keeps the rest of these settings and every token.
    pub writing: bool,
    /// The resources, such as `pages`, that write scopes may be used for.
    pub resources: Vec<String>,
    /// The roles whose members may make tokens with write scopes.
    pub write_roles: Vec<String>,
    /// The longest a token with write scopes may last.
    pub max_days: i64,
    /// How many tokens a person may have on the site.
    pub max_tokens: i64,
}

impl Default for ApiSettings {
    fn default() -> Self {
        Self {
            writing: false,
            resources: Vec::new(),
            write_roles: vec![SUPER_ROLE.to_owned()],
            max_days: MAX_DAYS,
            max_tokens: MAX_TOKENS,
        }
    }
}

#[derive(db::FromRow)]
struct Row {
    key: String,
    value: String,
}

fn lines(value: &str) -> Vec<String> {
    value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

impl ApiSettings {
    /// This site's settings.
    pub async fn of_site() -> laravel::Result<Self> {
        let rows: Vec<Row> = settings::on_site()
            // `_` matches any character here; the prefix check below is exact.
            .filter(db::col("key").like(format!("{PREFIX}%")))
            .get()
            .await?;
        let stored: BTreeMap<&str, &str> = rows
            .iter()
            .filter_map(|row| Some((row.key.strip_prefix(PREFIX)?, row.value.as_str())))
            .collect();

        let mut found = Self::default();
        if let Some(writing) = stored.get("writing") {
            found.writing = *writing == "1";
        }
        if let Some(resources) = stored.get("resources") {
            found.resources = lines(resources);
        }
        if let Some(roles) = stored.get("write_roles") {
            found.write_roles = lines(roles);
        }
        if let Some(days) = stored.get("max_days").and_then(|days| days.parse().ok()) {
            found.max_days = days;
        }
        if let Some(tokens) = stored.get("max_tokens").and_then(|tokens| tokens.parse().ok()) {
            found.max_tokens = tokens;
        }

        Ok(found)
    }

    pub async fn save(&self) -> laravel::Result<()> {
        let values = [
            ("writing", if self.writing { "1" } else { "0" }.to_owned()),
            ("resources", self.resources.join("\n")),
            ("write_roles", self.write_roles.join("\n")),
            ("max_days", self.max_days.to_string()),
            ("max_tokens", self.max_tokens.to_string()),
        ];
        for (key, value) in values {
            settings::put(&format!("{PREFIX}{key}"), &value).await?;
        }

        Ok(())
    }

    /// Whether a token's write scope for `resource` may be used now.
    pub fn may_write(&self, resource: &str) -> bool {
        self.writing && self.resources.iter().any(|allowed| allowed == resource)
    }
}
