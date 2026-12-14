//! What staff chose under Admin → Settings → Sitemap, per site: the pages and groups left out, and
//! addresses added by hand. Everything else the modules list is in, so a new page is listed without
//! anyone choosing it. Kept in `settings` under `sitemap.`, so it follows the site.

use std::collections::{BTreeMap, HashSet};

use laravel::db;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::support::settings;

const PREFIX: &str = "sitemap.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export, rename = "SitemapChoices")]
#[serde(rename_all = "camelCase")]
pub struct Choices {
    /// Pages left out, as `<module>:<key>`, such as `pages:page:12`.
    pub left_out: Vec<String>,
    /// Whole groups left out, new pages in them included, as `<module>:<group>`, such as
    /// `pages:Tags`.
    pub groups_left_out: Vec<String>,
    /// Addresses on the site no module lists, each starting with `/`.
    pub extra: Vec<String>,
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

/// How a page is named in the choices.
pub fn page_id(module: &str, key: &str) -> String {
    format!("{module}:{key}")
}

/// How a group is named in the choices.
pub fn group_id(module: &str, group: &str) -> String {
    format!("{module}:{group}")
}

impl Choices {
    /// This site's choices.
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

        Ok(Self {
            left_out: stored.get("left_out").map(|value| lines(value)).unwrap_or_default(),
            groups_left_out: stored
                .get("groups_left_out")
                .map(|value| lines(value))
                .unwrap_or_default(),
            extra: stored.get("extra").map(|value| lines(value)).unwrap_or_default(),
        })
    }

    pub async fn save(&self) -> laravel::Result<()> {
        for (key, values) in [
            ("left_out", &self.left_out),
            ("groups_left_out", &self.groups_left_out),
            ("extra", &self.extra),
        ] {
            settings::put(&format!("{PREFIX}{key}"), &values.join("\n")).await?;
        }
        Ok(())
    }

    /// What decides whether each page is listed, for many pages at once.
    pub fn filter(&self) -> Filter<'_> {
        Filter {
            pages: self.left_out.iter().map(String::as_str).collect(),
            groups: self.groups_left_out.iter().map(String::as_str).collect(),
        }
    }
}

pub struct Filter<'a> {
    pages: HashSet<&'a str>,
    groups: HashSet<&'a str>,
}

impl Filter<'_> {
    /// Whether `module`'s page `key` in `group` is listed.
    pub fn lists(&self, module: &str, group: &str, key: &str) -> bool {
        !self.groups.contains(group_id(module, group).as_str()) && !self.pages.contains(page_id(module, key).as_str())
    }

    /// Whether `module`'s `group` is listed as a whole.
    pub fn lists_group(&self, module: &str, group: &str) -> bool {
        !self.groups.contains(group_id(module, group).as_str())
    }
}
