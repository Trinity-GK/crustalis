//! A module's own AI tool, for assistants connected through the mcp module (docs/ai-assistants.md):
//! a read-only search over this module's recipes by their typed fields. Copy it as a starting
//! point: arguments read with `tools::args`, the permission offered on and checked again, the
//! current site only, a capped list, plain JSON back.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::RECIPE;
use cms_kernel::models::{Permission, User};
use cms_kernel::tools::{Effect, Tool, ToolFuture, args, limit};
use cms_module_pages::models::Page;
use cms_module_pages::support::content_types::Action;

pub const TOOLS: &[Tool] = &[Tool {
    name: "examples_recipes_find",
    title: "Find recipes",
    description: "Finds recipes (the examples module's content type) by how long they take and whether they're vegetarian, quickest first. Read one in full with content_get.",
    input: r#"{"type":"object","properties":{"max_minutes":{"type":"integer","minimum":1},"vegetarian":{"type":"boolean"},"limit":{"type":"integer","minimum":1,"maximum":100}},"additionalProperties":false}"#,
    effect: Effect::Read,
    permission: Some(Permission::Module("examples.recipes_view")),
    run: find,
}];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filters {
    max_minutes: Option<i64>,
    vegetarian: Option<bool>,
    limit: Option<u64>,
}

fn find(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let filters: Filters = args(input)?;
        laravel::abort_unless(RECIPE.allows(user, Action::View).await?, 403)?;

        let mut found: Vec<(i64, Value)> = Page::on_site()
            .filter(Page::content_type.eq(RECIPE.key) & Page::deleted_at.is_null())
            .get()
            .await?
            .into_iter()
            .filter_map(|recipe| {
                let fields = RECIPE.values(&recipe);
                let minutes = fields.get("minutes").and_then(Value::as_i64).unwrap_or(i64::MAX);
                let vegetarian = fields.get("vegetarian").and_then(Value::as_bool).unwrap_or(false);
                let fits = filters.max_minutes.is_none_or(|max| minutes <= max)
                    && filters.vegetarian.is_none_or(|wanted| wanted == vegetarian);
                fits.then(|| {
                    let summary = json!({
                        "id": recipe.id,
                        "title": recipe.title,
                        "status": recipe.status,
                        "minutes": fields.get("minutes"),
                        "vegetarian": vegetarian,
                        "difficulty": fields.get("difficulty"),
                    });
                    (minutes, summary)
                })
            })
            .collect();
        found.sort_by_key(|(minutes, _)| *minutes);
        let recipes: Vec<Value> = found
            .into_iter()
            .take(limit(filters.limit) as usize)
            .map(|(_, summary)| summary)
            .collect();

        Ok(json!({ "recipes": recipes }))
    })
}
