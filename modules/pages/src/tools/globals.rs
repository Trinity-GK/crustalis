//! The site's globals (`support::globals`): reading and filling them in (`globals.edit`), and
//! defining them (`content_model.manage`), as Admin → Globals and Admin → Content model do.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::models::ContentGlobal;
use crate::support::globals::{self, Definition};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "globals_list",
        title: "Read the site's globals",
        description: "Lists the site's globals (details every page may show, such as the company's address or the footer text): each one's key, name, fields with their kinds and limits, current values and, per language, its translated text fields.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: None,
        run: list,
    },
    Tool {
        name: "globals_update",
        title: "Fill in a global",
        description: "Saves a global's values by its key: send every field you want kept as {field: value}, in the shape its kind takes (as content fields do). With `locale` (another of the site's languages), sends only that language's text, long-text and Markdown fields instead; fields left out show the original's.",
        input: r#"{"type":"object","properties":{"key":{"type":"string"},"locale":{"type":"string","description":"Another of the site's languages; leave out for the original."},"fields":{"type":"object"}},"required":["key","fields"]}"#,
        effect: Effect::Write,
        permission: Some(crate::permissions::GLOBALS_EDIT),
        run: update,
    },
    Tool {
        name: "globals_define",
        title: "Add or change a global",
        description: "Adds a global to the site, or replaces the fields of one added earlier (by its key): a name and fields of the same kinds content_types_define takes. Templates read it as globals.{key}.{field}; globals_update fills it in. Its key never changes.",
        input: r#"{"type":"object","properties":{"key":{"type":"string","description":"2-40 lowercase letters, digits and underscores, starting with a letter"},"name":{"type":"string","maxLength":60},"fields":{"type":"array","maxItems":50,"items":{"type":"object","properties":{"key":{"type":"string"},"label":{"type":"string","maxLength":80},"kind":{"type":"string","enum":["text","long_text","markdown","number","toggle","date","date_time","choice","media","reference","link","colour","location","phone","money","address","hours","group"]},"required":{"type":"boolean"}},"required":["key","label","kind"]}}},"required":["key","name","fields"]}"#,
        effect: Effect::Write,
        permission: Some(crate::permissions::CONTENT_MODEL_MANAGE),
        run: define,
    },
    Tool {
        name: "globals_remove",
        title: "Remove a global",
        description: "Removes a global and its values, by its key. Templates that show it show nothing in its place.",
        input: r#"{"type":"object","properties":{"key":{"type":"string"}},"required":["key"]}"#,
        effect: Effect::Remove,
        permission: Some(crate::permissions::CONTENT_MODEL_MANAGE),
        run: remove,
    },
];

fn list(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let languages = cms_kernel::support::i18n::locales();
        let mut listed = Vec::new();
        for row in ContentGlobal::on_site().order_by(ContentGlobal::key).get().await? {
            let translations: Map<String, Value> = languages
                .supported()
                .into_iter()
                .filter(|locale| *locale != languages.content_default())
                .map(|locale| {
                    let values = json!(globals::values(&row, Some(&locale)));
                    (locale, values)
                })
                .collect();
            listed.push(json!({
                "key": row.key,
                "name": row.name,
                "fields": globals::schema(&row).fields,
                "values": globals::values(&row, None),
                "translations": translations,
            }));
        }
        Ok(json!({ "globals": listed }))
    })
}

#[derive(Deserialize)]
struct UpdateArgs {
    key: String,
    locale: Option<String>,
    fields: Map<String, Value>,
}

fn update(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let UpdateArgs { key, locale, fields } = args(input)?;
        let row = defined(&key)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("There's no global \"{key}\".")))?;
        let row = globals::save(user, row, locale.as_deref(), &fields).await?;
        Ok(json!({ "result": "saved", "key": row.key, "values": globals::values(&row, locale.as_deref()) }))
    })
}

fn define(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let definition: Definition = args(input)?;
        let existing = defined(&definition.key).await?;
        let added = existing.is_none();
        let row = globals::define(user, &definition, existing).await?;
        Ok(json!({ "result": if added { "added" } else { "saved" }, "key": row.key }))
    })
}

#[derive(Deserialize)]
struct KeyArgs {
    key: String,
}

fn remove(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let KeyArgs { key } = args(input)?;
        let row = defined(&key)
            .await?
            .ok_or_else(|| laravel::abort_with(404, format!("There's no global \"{key}\".")))?;
        globals::remove(user, row).await?;
        Ok(json!({ "result": "removed", "key": key }))
    })
}

async fn defined(key: &str) -> laravel::Result<Option<ContentGlobal>> {
    ContentGlobal::on_site()
        .filter(ContentGlobal::key.eq(key))
        .first()
        .await
}
