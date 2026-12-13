//! A plugin's settings on the current site (`plugins.manage`), drawn from its manifest and checked
//! like a module's.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Map, Value};

use cms_kernel::http::precognition::Form;
use cms_kernel::models::User;

use super::{configure, loaded, values};
use crate::models::Plugin;
use crate::registry;

#[laravel::input]
#[validate(authenticated)]
pub struct SettingsInput {
    /// The new value of each setting, by key; a missing toggle is off and missing text is empty.
    #[serde(default)]
    values: Map<String, Value>,
}

pub async fn edit(plugin: Plugin) -> laravel::Result<Page> {
    let loaded = loaded(&plugin).await?;
    let stored = values(&plugin, &loaded).await?;
    let values: Map<String, Value> = loaded
        .settings
        .iter()
        .map(|setting| {
            let value = stored.get(setting.key).map_or("", String::as_str);
            (setting.key.to_owned(), registry::as_json(setting, value))
        })
        .collect();

    Ok(inertia::render(
        "admin/plugins/Settings",
        props! {
            "plugin" => serde_json::json!({
                "id": plugin.id,
                "name": loaded.manifest.name,
                "enabled": registry::here().iter().any(|active| active.plugin.id == plugin.id),
            }),
            "fields" => loaded.settings.iter().map(|setting| setting.field()).collect::<Vec<_>>(),
            values,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    plugin: Plugin,
    Form(input): Form<SettingsInput>,
) -> laravel::Result<Redirect> {
    let loaded = loaded(&plugin).await?;
    configure(&user, &plugin, &loaded, &input.values).await?;
    inertia::flash("toast", "Settings saved.")?;

    Ok(Redirect::back())
}
