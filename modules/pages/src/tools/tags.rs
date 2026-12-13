//! Tags, for content tools to reuse.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::models::Tag;
use crate::support::content_types::{self, Action};
use cms_kernel::models::User;
use cms_kernel::support::queries::escape_like;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};

pub const TOOLS: &[Tool] = &[Tool {
    name: "tags_list",
    title: "List tags",
    description: "This site's tags with how many pages and posts carry each, most used first, so new content can reuse an existing tag instead of a near-duplicate. Set tags with content_create or content_update.",
    input: r#"{"type":"object","properties":{"search":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100}}}"#,
    effect: Effect::Read,
    permission: None,
    run: tags,
}];

#[derive(Deserialize)]
struct TagFilters {
    search: Option<String>,
    limit: Option<u64>,
}

fn tags(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: TagFilters = args(input)?;
        laravel::abort_unless(
            content_types::PAGE.allows(user, Action::View).await? || any_type_visible(user).await?,
            403,
        )?;
        let mut query = Tag::on_site();
        if let Some(search) = filters
            .search
            .as_deref()
            .map(str::trim)
            .filter(|search| !search.is_empty())
        {
            query = query.filter(Tag::name.like(format!("%{}%", escape_like(search))));
        }
        let mut tags = Vec::new();
        for tag in query.get().await? {
            let used = tag.pages().count().await?;
            tags.push((used, tag));
        }
        tags.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        let tags: Vec<Value> = tags
            .into_iter()
            .take(limit(filters.limit) as usize)
            .map(|(used, tag)| json!({ "name": tag.name, "slug": tag.slug, "used_by": used }))
            .collect();
        Ok(json!({ "tags": tags }))
    })
}

async fn any_type_visible(user: &User) -> laravel::Result<bool> {
    for kind in content_types::all() {
        if kind.allows(user, Action::View).await? {
            return Ok(true);
        }
    }
    Ok(false)
}
