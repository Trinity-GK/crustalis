//! Admin → Settings → Sitemap (`sitemap.manage`): every page the running modules serve to visitors,
//! grouped as they list them, to leave pages or whole groups out of `/sitemap.xml`, and addresses
//! no module lists to add.

use std::collections::BTreeSet;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::modules::public_pages;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::{content_cache, i18n};

use crate::choices::{self, Choices};
use crate::sitemap::LARGEST;

/// The most addresses staff may add by hand.
const MOST_EXTRA: usize = 1_000;

/// A heading on the screen: one module's pages under one group.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "SitemapGroup")]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// `<module>:<group>`, as the choices name it.
    pub id: String,
    pub module: String,
    /// In English, translated on the screen.
    pub name: String,
    pub listed: bool,
    pub pages: Vec<PageRow>,
}

/// A page on the screen.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "SitemapPage")]
#[serde(rename_all = "camelCase")]
pub struct PageRow {
    /// `<module>:<key>`, as the choices name it.
    pub id: String,
    pub path: String,
    pub title: String,
    pub listed: bool,
    /// The other languages it's listed in too.
    pub languages: Vec<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let choices = Choices::of_site().await?;
    let groups = groups(&choices).await?;
    let addresses = listed_addresses().await?;

    Ok(inertia::render(
        "admin/sitemap/Index",
        props! {
            "groups" => groups,
            "choices" => choices,
            "addresses" => addresses,
            "largest" => LARGEST,
            "sitemapUrl" => format!("{}/sitemap.xml", cms_kernel::support::seo::site_base()),
        },
    ))
}

/// Every running module's public pages, under their groups, with whether `choices` list each.
pub async fn groups(choices: &Choices) -> laravel::Result<Vec<Group>> {
    let filter = choices.filter();
    let mut groups: Vec<Group> = Vec::new();
    for (module, page) in public_pages::all().await? {
        let id = choices::group_id(module, &page.group);
        let index = match groups.iter().position(|group| group.id == id) {
            Some(index) => index,
            None => {
                groups.push(Group {
                    id,
                    module: module.to_owned(),
                    name: page.group.clone(),
                    listed: filter.lists_group(module, &page.group),
                    pages: Vec::new(),
                });
                groups.len() - 1
            }
        };
        groups[index].pages.push(PageRow {
            id: choices::page_id(module, &page.key),
            listed: filter.lists(module, &page.group, &page.key),
            languages: page
                .languages
                .iter()
                .filter(|(_, path)| *path != page.path)
                .map(|(locale, _)| locale.clone())
                .collect(),
            path: page.path,
            title: page.title,
        });
    }
    Ok(groups)
}

/// How many addresses the sitemap lists now, a page in several languages once in each.
pub async fn listed_addresses() -> laravel::Result<usize> {
    let listed = crate::sitemap::listed().await?;
    Ok(listed
        .iter()
        .map(|page| page.languages.len().max(1))
        .sum::<usize>()
        .min(LARGEST))
}

#[laravel::input]
#[validate(authenticated)]
pub struct ChoicesInput {
    #[serde(default)]
    #[validate(max_items(50_000), each(max_length(300)))]
    pub left_out: Vec<String>,
    #[serde(default)]
    #[validate(max_items(1_000), each(max_length(300)))]
    pub groups_left_out: Vec<String>,
    #[serde(default)]
    #[validate(each(max_length(2_000)))]
    pub extra: Vec<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<ChoicesInput>,
) -> laravel::Result<Redirect> {
    choose(&user, input).await?;
    inertia::flash("toast", "Sitemap saved.")?;

    Ok(Redirect::back())
}

/// Keeps `input` as the site's choices, after checking the added addresses, and records the change.
pub async fn choose(user: &User, input: ChoicesInput) -> laravel::Result<Choices> {
    let mut errors = InvalidInput::new();
    let mut extra = BTreeSet::new();
    for line in input
        .extra
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
    {
        match address(line) {
            Some(path) => {
                extra.insert(path);
            }
            None => {
                errors.add(
                    "extra",
                    i18n::translate_with(
                        &i18n::current(),
                        ":address isn't an address on this site, like /about.",
                        &[("address", line)],
                    ),
                );
                break;
            }
        }
    }
    if extra.len() > MOST_EXTRA {
        errors.add("extra", i18n::trans("Add up to 1,000 addresses."));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let before = Choices::of_site().await?;
    let tidy = |list: Vec<String>| -> Vec<String> {
        list.into_iter()
            .map(|id| id.trim().to_owned())
            .filter(|id| !id.is_empty())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    };
    let after = Choices {
        left_out: tidy(input.left_out),
        groups_left_out: tidy(input.groups_left_out),
        extra: extra.into_iter().collect(),
    };
    if after != before {
        after.save().await?;
        content_cache::changed().await?;
        Entry::new(
            "sitemap.updated",
            format!(
                "Changed the sitemap: {} pages and {} groups left out, {} addresses added",
                after.left_out.len(),
                after.groups_left_out.len(),
                after.extra.len()
            ),
        )
        .by(user.id)
        .with(serde_json::json!({ "before": before, "after": after }))
        .record()
        .await;
    }

    Ok(after)
}

/// `line` as an address on this site: a path from `/`, with no scheme or host, spaces or control
/// characters.
pub fn address(line: &str) -> Option<String> {
    let valid = line.starts_with('/')
        && !line.starts_with("//")
        && !line.contains('\\')
        && !line.chars().any(|c| c.is_whitespace() || c.is_control());
    valid.then(|| line.to_owned())
}
