//! The assistant's tools for Admin → Settings → Sitemap, through the same checks as the screen.

use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::MANAGE;
use crate::admin::{ChoicesInput, choose, groups, listed_addresses};
use crate::choices::Choices;
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};
use laravel::validation::Validate;

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "sitemap_pages",
        title: "Read the sitemap's pages",
        description: "Lists every page the site's modules serve to visitors, under the groups they list them in, with whether /sitemap.xml lists each one, and the addresses staff added by hand. Page and group ids are what sitemap_choose takes.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: pages,
    },
    Tool {
        name: "sitemap_choose",
        title: "Choose what the sitemap lists",
        description: "Leaves pages or whole groups out of /sitemap.xml or lists them again, by their ids from sitemap_pages, and adds or removes addresses on this site (paths from /) that no module lists. A group left out leaves its new pages out too. Drafts and pages hidden from search engines are never listed.",
        input: r#"{"type":"object","properties":{"leave_out_pages":{"type":"array","items":{"type":"string","maxLength":300},"maxItems":500},"list_pages":{"type":"array","items":{"type":"string","maxLength":300},"maxItems":500},"leave_out_groups":{"type":"array","items":{"type":"string","maxLength":300},"maxItems":100},"list_groups":{"type":"array","items":{"type":"string","maxLength":300},"maxItems":100},"add_addresses":{"type":"array","items":{"type":"string","maxLength":2000},"maxItems":100,"description":"Paths starting with /, like /landing."},"remove_addresses":{"type":"array","items":{"type":"string","maxLength":2000},"maxItems":100}}}"#,
        effect: Effect::Write,
        permission: Some(MANAGE),
        run: change,
    },
];

fn pages(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let choices = Choices::of_site().await?;
        Ok(json!({
            "groups": groups(&choices).await?,
            "added_by_hand": choices.extra,
            "addresses_listed": listed_addresses().await?,
        }))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    #[serde(default)]
    leave_out_pages: Vec<String>,
    #[serde(default)]
    list_pages: Vec<String>,
    #[serde(default)]
    leave_out_groups: Vec<String>,
    #[serde(default)]
    list_groups: Vec<String>,
    #[serde(default)]
    add_addresses: Vec<String>,
    #[serde(default)]
    remove_addresses: Vec<String>,
}

/// `list` with `add` in it and `remove` taken out.
fn changed(list: Vec<String>, add: Vec<String>, remove: &[String]) -> Vec<String> {
    let mut set: BTreeSet<String> = list.into_iter().chain(add).collect();
    for entry in remove {
        set.remove(entry.trim());
    }
    set.into_iter().collect()
}

fn change(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let change: Change = args(input)?;
        let current = Choices::of_site().await?;
        let input = ChoicesInput {
            left_out: changed(current.left_out, change.leave_out_pages, &change.list_pages),
            groups_left_out: changed(current.groups_left_out, change.leave_out_groups, &change.list_groups),
            extra: changed(current.extra, change.add_addresses, &change.remove_addresses),
        };
        input.validate().await?;
        let saved = choose(user, input).await?;
        Ok(json!({ "choices": saved, "addresses_listed": listed_addresses().await? }))
    })
}
