//! Admin → Settings → API (`api.manage`): whether the API may write on this site and to what, who
//! may make tokens that write, how long those last, every person's token that works here, the apps
//! registered for the site (`apps`) and its integrations (`integrations`).

pub mod app_connections;
pub mod apps;
pub mod integrations;
pub mod tokens;

use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::{Role, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;

use crate::models::KIND_PERSONAL;
use crate::models::PersonalAccessToken;
use crate::scopes;
use crate::settings::ApiSettings;
use crate::tokens::say;

/// How many tokens the screen lists, most recently made first.
const LISTED: u64 = 200;

#[laravel::input]
#[validate(authenticated)]
pub struct SettingsInput {
    writing: bool,
    #[serde(default)]
    #[validate(max_items(50))]
    resources: Vec<String>,
    #[serde(default)]
    #[validate(max_items(50))]
    write_roles: Vec<String>,
    #[validate(required, between(1, 365).message("Choose from 1 to 365 days."))]
    max_days: i64,
    #[validate(required, between(1, 100).message("Choose from 1 to 100 tokens."))]
    max_tokens: i64,
}

/// A token as staff see it: whose it is, never its hash.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ApiTokenOnSite")]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    #[serde(flatten)]
    #[ts(flatten)]
    token: PersonalAccessToken,
    owner: Option<String>,
    writes: bool,
}

#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ApiRoleOption")]
pub struct RoleOption {
    key: String,
    name: String,
}

pub async fn index(session: Session) -> laravel::Result<Page> {
    let tokens = PersonalAccessToken::query()
        .filter(PersonalAccessToken::kind.eq(KIND_PERSONAL))
        .filter(PersonalAccessToken::site_id.eq(Some(sites::current_id())) | PersonalAccessToken::site_id.is_null())
        .order_by(PersonalAccessToken::id.desc())
        .limit(LISTED)
        .get()
        .await?;
    let ids: Vec<u64> = tokens.iter().map(|token| token.user_id).collect();
    let owners: BTreeMap<u64, String> = User::query()
        .filter(User::id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|user| (user.id, format!("{} <{}>", user.name, user.email)))
        .collect();
    let tokens: Vec<Listed> = tokens
        .into_iter()
        .map(|token| Listed {
            owner: owners.get(&token.user_id).cloned(),
            writes: token
                .scopes()
                .iter()
                .any(|ability| !ability.ends_with(":read") && ability != "*"),
            token,
        })
        .collect();

    let roles: Vec<RoleOption> = Role::query()
        .order_by(Role::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|role| RoleOption {
            key: role.key,
            name: role.name,
        })
        .collect();

    Ok(inertia::render(
        "admin/api/Index",
        props! {
            "settings" => ApiSettings::of_site().await?,
            "resources" => scopes::writable_resources(&laravel::config()),
            "scopes" => scopes::listed(&laravel::config()),
            "apps" => apps::listed().await?,
            "integrations" => integrations::listed().await?,
            "integrationToken" => session.pull::<String>(integrations::CREATED),
            roles,
            tokens,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<SettingsInput>,
) -> laravel::Result<Redirect> {
    let resources = scopes::writable_resources(&laravel::config());
    let roles: Vec<String> = Role::query().pluck(Role::key).await?;
    let mut errors = InvalidInput::new();
    if let Some(unknown) = input
        .resources
        .iter()
        .find(|resource| !resources.contains(&resource.as_str()))
    {
        errors.add(
            "resources",
            say(
                "Nothing can be written to :resource through the API.",
                &[("resource", unknown)],
            ),
        );
    }
    if let Some(unknown) = input.write_roles.iter().find(|role| !roles.contains(role)) {
        errors.add("write_roles", say("There's no role :role.", &[("role", unknown)]));
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let before = ApiSettings::of_site().await?;
    let mut after = ApiSettings {
        writing: input.writing,
        resources: input.resources,
        write_roles: input.write_roles,
        max_days: input.max_days,
        max_tokens: input.max_tokens,
    };
    after.resources.sort();
    after.resources.dedup();
    after.write_roles.sort();
    after.write_roles.dedup();
    after.save().await?;

    let summary = match (before.writing, after.writing) {
        (false, true) if after.resources.is_empty() => "Turned on writing through the API, to nothing yet".to_owned(),
        (false, true) => format!("Let the API write to {}", after.resources.join(", ")),
        (true, false) => "Stopped the API writing".to_owned(),
        _ => "Changed the API settings".to_owned(),
    };
    Entry::new("api.settings_updated", summary)
        .by(user.id)
        .with(serde_json::json!({ "before": before, "after": after }))
        .record()
        .await;
    inertia::flash("toast", "API settings saved.")?;

    Ok(Redirect::back())
}
