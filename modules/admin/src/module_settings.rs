//! A module's settings under Admin → Settings, drawn from what the module declares
//! (`Module::settings`). The route group requires `settings.manage`.

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::{Map, Value, json};

use cms_kernel::models::User;
use cms_kernel::modules::{self, Module, settings, title};
use cms_kernel::support::audit::Entry;

#[laravel::input]
#[validate(authenticated)]
pub struct ModuleSettingsInput {
    /// The new value of each setting, by key; a missing toggle is off and missing text is empty.
    #[serde(default)]
    values: Map<String, Value>,
}

pub async fn edit(Params(name): Params<String>) -> laravel::Result<Page> {
    let module = find(&name)?;
    let values = settings::of(name.clone()).await?;
    let fields: Vec<_> = module.settings().iter().map(|setting| setting.field()).collect();

    Ok(inertia::render(
        "admin/ModuleSettings",
        props! {
            "module" => json!({ "name": module.name(), "title": title(module.name()) }),
            fields,
            "values" => values.json(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(name): Params<String>,
    Valid(input): Valid<ModuleSettingsInput>,
) -> laravel::Result<Redirect> {
    let module = find(&name)?;
    let current = settings::of(name.clone()).await?;

    let mut accepted = BTreeMap::new();
    let mut kept_secrets = Vec::new();
    let mut errors = InvalidInput::new();
    for setting in module.settings() {
        let sent = input.values.get(setting.key).cloned().unwrap_or(match setting.kind {
            settings::Kind::Toggle => Value::Bool(false),
            _ => Value::Null,
        });
        if setting.keeps(&sent) {
            if !current.stored(setting.key).is_empty() {
                kept_secrets.push(setting.key);
            }
            continue;
        }
        match setting.accept(&sent) {
            Ok(value) => {
                accepted.insert(setting.key, value);
            }
            Err(message) => {
                errors.add(format!("values.{}", setting.key), message);
            }
        }
    }
    // A saved key goes only where it was entered for: whoever changes where it's sent enters it again.
    let moved = module.settings().iter().any(|setting| {
        setting.destination
            && accepted
                .get(setting.key)
                .is_some_and(|value| value != current.stored(setting.key))
    });
    if moved {
        for key in kept_secrets {
            errors.add(
                format!("values.{key}"),
                "Enter the key again, or remove it: where it’s sent has changed.",
            );
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    settings::save(module.name(), &accepted).await?;

    Entry::new(
        "module_settings.updated",
        format!("Updated the “{}” settings", title(module.name())),
    )
    .by(user.id)
    .record()
    .await;

    inertia::flash("toast", "Settings saved.")?;

    Ok(Redirect::back())
}

fn find(name: &str) -> laravel::Result<&'static dyn Module> {
    match modules::with_settings(name) {
        Some(module) => Ok(module),
        None => laravel::abort!(404),
    }
}
