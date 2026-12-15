//! The assistant's tools for Admin → Profiles, through the same checks as the screen.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::MANAGE;
use crate::admin::set_hidden;
use crate::models::Profile;
use cms_kernel::models::User;
use cms_kernel::support::queries::escape_like;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "profiles_list",
        title: "Find member profiles",
        description: "Lists this site's member profiles, newest first, optionally only those whose handle or display name contains `search`, or only hidden ones: id, handle, display name, bio, links, whether its member turned it on and whether staff hid it. At most 50.",
        input: r#"{"type":"object","properties":{"search":{"type":"string","maxLength":100},"hidden_only":{"type":"boolean"}}}"#,
        effect: Effect::Read,
        permission: Some(MANAGE),
        run: list,
    },
    Tool {
        name: "profiles_hide",
        title: "Hide or show a profile",
        description: "Hides a member's profile (its page answers 404 and its member is told it's hidden) or shows it again, by its id from profiles_list. Audited.",
        input: r#"{"type":"object","properties":{"id":{"type":"integer","minimum":1},"hidden":{"type":"boolean"}},"required":["id","hidden"]}"#,
        effect: Effect::Write,
        permission: Some(MANAGE),
        run: hide,
    },
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    #[serde(default)]
    search: String,
    #[serde(default)]
    hidden_only: bool,
}

fn list(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let search: Search = args(input)?;
        let mut query = Profile::on_site();
        if search.hidden_only {
            query = query.filter(Profile::hidden_at.is_not_null());
        }
        let text = search.search.trim().to_lowercase();
        if !text.is_empty() {
            let pattern = format!("%{}%", escape_like(&text));
            query = query.filter(Profile::handle.like(pattern.clone()) | Profile::display_name.like(pattern));
        }
        let profiles = query.order_by(Profile::id.desc()).limit(50).get().await?;
        Ok(json!({
            "profiles": profiles.iter().map(|profile| json!({
                "id": profile.id,
                "handle": profile.handle,
                "display_name": profile.display_name,
                "bio": profile.bio,
                "links": profile.link_list(),
                "turned_on": profile.public,
                "hidden": profile.hidden_at.is_some(),
            })).collect::<Vec<_>>(),
        }))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hide {
    id: u64,
    hidden: bool,
}

fn hide(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let hide: Hide = args(input)?;
        let profile = Profile::on_site()
            .find(hide.id)
            .await?
            .ok_or_else(|| laravel::abort_with(404, "No such profile: use an id from profiles_list."))?;
        set_hidden(user, profile, hide.hidden).await?;
        Ok(json!({ "hidden": hide.hidden }))
    })
}
