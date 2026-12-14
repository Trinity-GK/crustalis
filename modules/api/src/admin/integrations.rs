//! Integrations under Admin → Settings → API: access for a server rather than a person, such as an
//! import or a sync. Each is a service account (a user that can't sign in, `User::service_account`)
//! with a role on this site, and one token staff make here. Its token must expire, may be limited
//! to some addresses, and is rotated or revoked here; what it may do follows its role, as for people.

use std::collections::BTreeMap;

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use cms_kernel::models::role::SUPER_ROLE;
use cms_kernel::models::{Role, SiteRole, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::{fingerprint, sites};

use crate::guard::TOKEN_PREFIX;
use crate::models::PersonalAccessToken;
use crate::models::{KIND_INTEGRATION, is_ip_entry};
use crate::scopes;
use crate::settings::ApiSettings;
use crate::tokens::say;

/// Where a new token is shown once, after making or rotating one.
pub const CREATED: &str = "api_integration_token";

#[laravel::input]
#[validate(authenticated)]
pub struct IntegrationInput {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(required, max_length(20))]
    role: String,
    #[serde(default)]
    #[validate(min_items(1), max_items(50), each(max_length(64)))]
    scopes: Vec<String>,
    /// Addresses (`203.0.113.7`) and ranges (`10.0.0.0/8`) its token works from; none for anywhere.
    #[serde(default)]
    #[validate(max_items(20), each(max_length(64)))]
    allowed_ips: Vec<String>,
    /// Needed when making one: an integration's token always expires.
    #[validate(min_value(1), max_value(365))]
    expires_in_days: Option<i64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct RotateInput {
    #[validate(required, between(1, 365).message("Choose from 1 to 365 days."))]
    expires_in_days: i64,
}

/// An integration as staff see it: never its token's hash.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ApiIntegration")]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    id: u64,
    name: String,
    role: String,
    scopes: Vec<String>,
    allowed_ips: Vec<String>,
    prefix: String,
    #[ts(type = "string | null")]
    last_used_at: Option<Timestamp>,
    #[ts(type = "string | null")]
    expires_at: Option<Timestamp>,
    #[ts(type = "string")]
    created_at: Timestamp,
}

fn on_this_site() -> laravel::db::Builder<PersonalAccessToken> {
    PersonalAccessToken::query()
        .filter(PersonalAccessToken::kind.eq(KIND_INTEGRATION))
        .filter(PersonalAccessToken::site_id.eq(Some(sites::current_id())))
}

/// This site's integrations, newest first.
pub async fn listed() -> laravel::Result<Vec<Listed>> {
    let tokens = on_this_site().order_by(PersonalAccessToken::id.desc()).get().await?;
    let ids: Vec<u64> = tokens.iter().map(|token| token.user_id).collect();
    let roles: BTreeMap<u64, String> = SiteRole::query()
        .filter(SiteRole::site_id.eq(sites::current_id()) & SiteRole::user_id.is_in(ids))
        .get()
        .await?
        .into_iter()
        .map(|own| (own.user_id, own.role))
        .collect();

    Ok(tokens
        .into_iter()
        .map(|token| Listed {
            id: token.id,
            role: roles.get(&token.user_id).cloned().unwrap_or_default(),
            scopes: token.scopes(),
            allowed_ips: token.allowed(),
            name: token.name,
            prefix: token.prefix,
            last_used_at: token.last_used_at,
            expires_at: token.expires_at,
            created_at: token.created_at,
        })
        .collect())
}

pub async fn store(
    Authenticated(staff): Authenticated<User>,
    session: Session,
    Valid(input): Valid<IntegrationInput>,
) -> laravel::Result<Redirect> {
    checked_role(&staff, &input.role).await?;
    let allowed_ips = checked_ips(&input.allowed_ips)?;
    let Some(days) = input.expires_in_days else {
        invalid!(expires_in_days => "An integration's token must expire.");
    };
    let token = new_token();

    let record = laravel::db::transaction(async |_| {
        let secret = laravel::str::random(64);
        let account = create!(User {
            name: &input.name,
            email: format!(
                "integration-{}@service.invalid",
                laravel::str::random(24).to_lowercase()
            ),
            password: secret.as_str(),
            email_verified_at: Some(laravel::now().timestamp()),
            service_account: true,
        })
        .await?;
        create!(SiteRole {
            site_id: sites::current_id(),
            user_id: account.id,
            role: &input.role,
        })
        .await?;
        let abilities = checked_scopes(&account, &input.scopes, days).await?;

        create!(PersonalAccessToken {
            user_id: account.id,
            site_id: Some(sites::current_id()),
            name: &input.name,
            token_hash: fingerprint::sha256(&token),
            prefix: prefix(&token),
            abilities: serde_json::to_string(&abilities)?,
            kind: KIND_INTEGRATION,
            allowed_ips,
            expires_at: Some(expiry(days)),
        })
        .await
    })
    .await?;

    session.flash(CREATED, token);
    Entry::new(
        "api_integration.created",
        format!("Made the integration “{}”", record.name),
    )
    .by(staff.id)
    .on("token", record.id)
    .with(json!({
        "role": input.role,
        "abilities": record.scopes(),
        "allowed_ips": record.allowed(),
        "expires_at": record.expires_at,
    }))
    .record()
    .await;
    inertia::flash(
        "toast",
        "Integration made. Copy its token now; it won't be shown again.",
    )?;

    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(staff): Authenticated<User>,
    mut token: PersonalAccessToken,
    Valid(input): Valid<IntegrationInput>,
) -> laravel::Result<Redirect> {
    let mut account = here(&token).await?;
    checked_role(&staff, &input.role).await?;
    let allowed_ips = checked_ips(&input.allowed_ips)?;
    let before = json!({
        "name": token.name,
        "role": account.role_here().await?,
        "abilities": token.scopes(),
        "allowed_ips": token.allowed(),
    });
    // Whatever the token has left of its life; a token that gains writing may not outlive the limit.
    let days_left = token.expires_at.map_or(1, |expires| {
        (expires.as_second() - laravel::now().timestamp().as_second()) / 86_400 + 1
    });

    laravel::db::transaction(async |_| {
        SiteRole::query()
            .filter(SiteRole::site_id.eq(sites::current_id()) & SiteRole::user_id.eq(account.id))
            .delete()
            .await?;
        create!(SiteRole {
            site_id: sites::current_id(),
            user_id: account.id,
            role: &input.role,
        })
        .await?;
        let abilities = checked_scopes(&account, &input.scopes, days_left).await?;
        update!(account { name: &input.name }).await?;
        update!(token {
            name: &input.name,
            abilities: serde_json::to_string(&abilities)?,
            allowed_ips,
        })
        .await
    })
    .await?;

    Entry::new(
        "api_integration.updated",
        format!("Changed the integration “{}”", token.name),
    )
    .by(staff.id)
    .on("token", token.id)
    .with(json!({
        "before": before,
        "after": {
            "name": token.name,
            "role": input.role,
            "abilities": token.scopes(),
            "allowed_ips": token.allowed(),
        },
    }))
    .record()
    .await;
    inertia::flash("toast", "Integration saved.")?;

    Ok(Redirect::back())
}

/// Removes an integration: its token stops at once, and its account is suspended rather than
/// deleted, so the audit log keeps its name. Staff can delete the account under Users.
pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    token: PersonalAccessToken,
) -> laravel::Result<Redirect> {
    let mut account = here(&token).await?;
    let (id, name) = (token.id, token.name.clone());

    laravel::db::transaction(async |_| {
        token.delete().await?;
        update!(account {
            suspended_at: Some(laravel::now().timestamp())
        })
        .await
    })
    .await?;

    Entry::new("api_integration.removed", format!("Removed the integration “{name}”"))
        .by(staff.id)
        .on("token", id)
        .with(json!({ "account": account.id }))
        .record()
        .await;
    inertia::flash("toast", "Integration removed. Its token no longer works.")?;

    Ok(Redirect::back())
}

/// A new token in place of the old one, which stops at once, with a new expiry. For a token that
/// may have leaked, or a routine change.
pub async fn rotate(
    Authenticated(staff): Authenticated<User>,
    session: Session,
    mut token: PersonalAccessToken,
    Valid(input): Valid<RotateInput>,
) -> laravel::Result<Redirect> {
    here(&token).await?;
    let settings = ApiSettings::of_site().await?;
    if writes(&token.scopes()) && input.expires_in_days > settings.max_days {
        let most = settings.max_days.to_string();
        invalid!(expires_in_days => say("A token that can write lasts at most :days days on this site.", &[("days", &most)]));
    }
    let secret = new_token();
    update!(token {
        token_hash: fingerprint::sha256(&secret),
        prefix: prefix(&secret),
        expires_at: Some(expiry(input.expires_in_days)),
        last_used_at: None::<Timestamp>,
    })
    .await?;

    session.flash(CREATED, secret);
    Entry::new(
        "api_integration.rotated",
        format!("Made a new token for the integration “{}”", token.name),
    )
    .by(staff.id)
    .on("token", token.id)
    .with(json!({ "expires_at": token.expires_at }))
    .record()
    .await;
    inertia::flash("toast", "New token made; the old one no longer works. Copy it now.")?;

    Ok(Redirect::back())
}

/// The integration's service account, if `token` is an integration's on this site; else 404.
async fn here(token: &PersonalAccessToken) -> laravel::Result<User> {
    let ours = token.is_integration() && token.site_id == Some(sites::current_id());
    laravel::abort_unless(ours, 404)?;
    let account = User::find(token.user_id).await?;
    let Some(account) = account.filter(|account| account.service_account) else {
        return Err(laravel::abort(404));
    };
    Ok(account)
}

/// A role staff may give: one that exists, isn't the administrators' (an integration gets only
/// what it needs), and grants nothing `staff` doesn't hold.
async fn checked_role(staff: &User, role: &str) -> laravel::Result<()> {
    if role == SUPER_ROLE {
        invalid!(role => "An integration can't be an administrator. Give it a role with only what it needs.");
    }
    if Role::first_where(Role::key.eq(role)).await?.is_none() {
        invalid!(role => say("There's no role :role.", &[("role", role)]));
    }
    if !staff.may_grant_role(role).await? {
        invalid!(role => "You can't give a role that may do more than you can.");
    }
    Ok(())
}

/// The addresses as stored: JSON, or `None` for anywhere.
fn checked_ips(entries: &[String]) -> laravel::Result<Option<String>> {
    let mut kept: Vec<String> = Vec::new();
    for entry in entries
        .iter()
        .map(|entry| entry.trim())
        .filter(|entry| !entry.is_empty())
    {
        if !is_ip_entry(entry) {
            invalid!(allowed_ips => say(":entry isn't an address or a range like 203.0.113.0/24.", &[("entry", entry)]));
        }
        if !kept.iter().any(|known| known == entry) {
            kept.push(entry.to_owned());
        }
    }
    Ok(match kept.is_empty() {
        true => None,
        false => Some(serde_json::to_string(&kept)?),
    })
}

/// The scopes in the API's order, each one the account's role could put on a token of its own on
/// this site; a token that writes may last no longer than the site allows.
async fn checked_scopes(account: &User, asked: &[String], days: i64) -> laravel::Result<Vec<String>> {
    let settings = ApiSettings::of_site().await?;
    let offered = scopes::offered_to(account, &settings).await?;
    if let Some(missing) = asked
        .iter()
        .find(|scope| !offered.iter().any(|offer| offer.key == scope.as_str()))
    {
        invalid!(scopes => say("This integration's role can't have the :scope scope on this site.", &[("scope", missing)]));
    }
    let abilities: Vec<String> = offered
        .iter()
        .filter(|offer| asked.iter().any(|scope| scope == offer.key))
        .map(|offer| offer.key.to_owned())
        .collect();
    if writes(&abilities) && days > settings.max_days {
        let most = settings.max_days.to_string();
        invalid!(expires_in_days => say("A token that can write lasts at most :days days on this site.", &[("days", &most)]));
    }
    Ok(abilities)
}

fn writes(abilities: &[String]) -> bool {
    abilities.iter().any(|ability| !ability.ends_with(":read"))
}

fn new_token() -> String {
    format!("{TOKEN_PREFIX}{}", laravel::str::random(40))
}

fn prefix(token: &str) -> String {
    token.chars().take(10).collect()
}

fn expiry(days: i64) -> Timestamp {
    laravel::now().plus(days.days()).timestamp()
}
