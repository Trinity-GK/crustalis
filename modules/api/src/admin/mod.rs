//! Admin → Settings → API (`api.manage`): whether the API may write on this site and to what, who
//! may make tokens that write, how long those last, which websites may write from a browser, how
//! often, every person's token that works here, the apps registered for the site (`apps`), its
//! integrations (`integrations`) and what the API wrote lately.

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

use cms_kernel::models::{AuditLog, Role, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;

use crate::models::KIND_PERSONAL;
use crate::models::PersonalAccessToken;
use crate::scopes;
use crate::settings::{self, ApiSettings};
use crate::tokens::say;

/// How many tokens the screen lists, most recently made first.
const LISTED: u64 = 200;
/// How many of the latest writes through the API the screen lists.
const RECENT_WRITES: u64 = 50;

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
    #[serde(default)]
    #[validate(max_items(20), each(max_length(200)))]
    browser_origins: Vec<String>,
    /// Left out, the limits stay as they are.
    #[validate(between(1, 600).message("Choose from 1 to 600 writes a minute."))]
    writes_per_minute: Option<i64>,
    #[validate(between(1, 6000).message("Choose from 1 to 6,000 writes a minute."))]
    site_writes_per_minute: Option<i64>,
}

#[laravel::query]
pub struct RecentFilter {
    /// Only one token's or app's writes, such as `api_token:12`.
    #[default]
    writes_by: String,
}

/// A change made through the API, from the audit log.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ApiWrite")]
#[serde(rename_all = "camelCase")]
pub struct Write {
    id: u64,
    description: String,
    /// The token or app, as it was named then.
    via: Option<String>,
    source: Option<String>,
    actor: Option<String>,
    #[ts(type = "string")]
    created_at: laravel::time::Timestamp,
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

/// The site's latest audit entries made through the API, maybe by one token or app.
async fn recent_writes(writes_by: &str) -> laravel::Result<Vec<Write>> {
    let mut query = AuditLog::on_site();
    query = if is_source(writes_by) {
        query.filter(AuditLog::source.eq(writes_by.to_owned()))
    } else {
        query.filter(AuditLog::source.like("api_token:%") | AuditLog::source.like("api_app:%"))
    };
    let entries = query.order_by(AuditLog::id.desc()).limit(RECENT_WRITES).get().await?;
    let actors = User::find_many(entries.iter().filter_map(|entry| entry.actor_id).collect::<Vec<_>>()).await?;

    Ok(entries
        .into_iter()
        .map(|entry| {
            let actor = entry
                .actor_id
                .and_then(|id| actors.iter().find(|actor| actor.id == id))
                .map(|actor| actor.name.clone());
            let via = entry
                .properties
                .as_ref()
                .and_then(|properties| properties["via"].as_str())
                .map(str::to_owned);
            let entry = entry.translated();
            Write {
                id: entry.id,
                description: entry.description,
                via,
                source: entry.source,
                actor,
                created_at: entry.created_at,
            }
        })
        .collect())
}

/// Whether `value` names one token or app, as the guard records it.
fn is_source(value: &str) -> bool {
    ["api_token:", "api_app:"].iter().any(|kind| {
        value
            .strip_prefix(kind)
            .is_some_and(|id| !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit()))
    })
}

pub async fn index(session: Session, Query(filter): Query<RecentFilter>) -> laravel::Result<Page> {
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
            "recentWrites" => recent_writes(&filter.writes_by).await?,
            "writesBy" => filter.writes_by,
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
    let mut origins = Vec::with_capacity(input.browser_origins.len());
    for entry in input
        .browser_origins
        .iter()
        .map(|entry| entry.trim())
        .filter(|entry| !entry.is_empty())
    {
        match settings::origin(entry) {
            Some(origin) => origins.push(origin),
            None => {
                errors.add(
                    "browser_origins",
                    say(
                        ":origin isn't a website's address, like https://app.example.com.",
                        &[("origin", entry)],
                    ),
                );
                break;
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }

    let before = ApiSettings::of_site().await?;
    origins.sort();
    origins.dedup();
    let mut after = ApiSettings {
        writing: input.writing,
        resources: input.resources,
        write_roles: input.write_roles,
        max_days: input.max_days,
        max_tokens: input.max_tokens,
        browser_origins: origins,
        writes_per_minute: input.writes_per_minute.unwrap_or(before.writes_per_minute),
        site_writes_per_minute: input.site_writes_per_minute.unwrap_or(before.site_writes_per_minute),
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
