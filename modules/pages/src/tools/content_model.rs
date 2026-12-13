//! Defining content types, as Admin → Content model does (`support::content_model`), for people
//! who hold `content_model.manage`.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::models::ContentModel;
use crate::support::content_model::{self, Definition};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "content_types_define",
        title: "Add or change a content type",
        description: "Adds a content type to the site, or replaces the definition of one added earlier (by its key): its names, its address prefix (items are at /{prefix}/{slug}), a sidebar icon and its fields. Every item already has a title, slug, Markdown body and excerpt; fields are the extras. Field kinds: text and long_text and markdown {max}, number {min,max}, toggle, date, choice {options: [[value, label]]}, media {many}, reference {types: type keys, many}, link, colour, group {fields, max} (a list of entries; groups don't nest). A type's key never changes, and its prefix only while it has no items. site_overview lists the existing types; content_create then adds items with `type` set to the key.",
        input: r#"{"type":"object","properties":{"key":{"type":"string","description":"2-40 lowercase letters, digits and underscores, starting with a letter"},"singular":{"type":"string","maxLength":60},"plural":{"type":"string","maxLength":60},"prefix":{"type":"string","description":"3-40 lowercase letters, digits and dashes"},"icon":{"type":"string","enum":["i-lucide-file-text","i-lucide-calendar","i-lucide-briefcase","i-lucide-book-open","i-lucide-map-pin","i-lucide-users","i-lucide-user","i-lucide-star","i-lucide-tag","i-lucide-shopping-bag","i-lucide-graduation-cap","i-lucide-circle-help","i-lucide-megaphone","i-lucide-image","i-lucide-video","i-lucide-music","i-lucide-trophy","i-lucide-building","i-lucide-heart","i-lucide-lightbulb"]},"fields":{"type":"array","maxItems":50,"items":{"type":"object","properties":{"key":{"type":"string"},"label":{"type":"string","maxLength":80},"kind":{"type":"string","enum":["text","long_text","markdown","number","toggle","date","date_time","choice","media","reference","link","colour","location","phone","money","address","hours","group"]},"required":{"type":"boolean"}},"required":["key","label","kind"]}}},"required":["key","singular","plural","prefix","icon","fields"]}"#,
        effect: Effect::Write,
        permission: Some(crate::permissions::CONTENT_MODEL_MANAGE),
        run: define,
    },
    Tool {
        name: "content_types_remove",
        title: "Remove a content type",
        description: "Removes a content type added with content_types_define, by its key. Only once it has no items left, including those in the trash; its sidebar entry, address and permissions go with it.",
        input: r#"{"type":"object","properties":{"key":{"type":"string"}},"required":["key"]}"#,
        effect: Effect::Remove,
        permission: Some(crate::permissions::CONTENT_MODEL_MANAGE),
        run: remove,
    },
];

fn define(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let definition: Definition = args(input)?;
        let existing = defined(&definition.key).await?;
        let added = existing.is_none();
        let row = content_model::define(user, &definition, existing).await?;
        Ok(json!({
            "result": if added { "added" } else { "saved" },
            "key": row.key,
            "address": format!("/{}", row.prefix),
        }))
    })
}

#[derive(Deserialize)]
struct KeyArgs {
    key: String,
}

fn remove(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let KeyArgs { key } = args(input)?;
        let Some(row) = defined(&key).await? else {
            return Err(laravel::abort(404));
        };
        content_model::remove(user, row).await?;
        Ok(json!({ "result": "removed", "key": key }))
    })
}

/// The current site's definition with `key`, if this site added it.
async fn defined(key: &str) -> laravel::Result<Option<ContentModel>> {
    ContentModel::on_site().filter(ContentModel::key.eq(key)).first().await
}
