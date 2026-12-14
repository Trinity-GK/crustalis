use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::PersonalAccessToken;
use crate::scopes;
use crate::settings::ApiSettings;
use cms_kernel::models::User;
use cms_kernel::support::{audit, fingerprint, sites};

pub const TOKEN_PREFIX: &str = "cms_";

/// Authenticates `Authorization: Bearer cms_…` API requests against hashed personal access tokens.
/// Expired tokens, tokens made on another site and suspended users are refused; the token's
/// abilities are kept in the request context for handlers to check...
#[singleton]
pub struct ApiTokens;

impl RequestGuard for ApiTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let Some(token) = request.bearer_token().filter(|token| token.starts_with(TOKEN_PREFIX)) else {
            return Ok(None);
        };

        let Some(mut record) =
            PersonalAccessToken::first_where(PersonalAccessToken::token_hash.eq(fingerprint::sha256(token))).await?
        else {
            return Ok(None);
        };

        if record.is_expired() || !record.serves_site(sites::current_id()) {
            return Ok(None);
        }

        let Some(user) = User::find(record.user_id).await? else {
            return Ok(None);
        };

        if user.is_suspended() {
            return Ok(None);
        }

        laravel::context::add_hidden("api_token_abilities", record.abilities.clone());
        laravel::context::add_hidden("api_token_id", record.id);
        // The audit log says each write came through the API, and with which token.
        audit::via(format!("API ({})", record.name));

        // Recording use at most once a minute keeps hot tokens from writing on every request...
        let stale = record
            .last_used_at
            .is_none_or(|used| laravel::now().timestamp().as_second() - used.as_second() > 60);
        if stale {
            update!(record {
                last_used_at: laravel::now()
            })
            .await?;
        }

        Ok(Some(user))
    }
}

/// The id of the token on the current API request.
pub fn token_id() -> Option<u64> {
    laravel::context::get_hidden::<u64>("api_token_id")
}

/// Whether the token on the current API request grants `ability`, like `pages:read`.
pub fn token_can(ability: &str) -> bool {
    laravel::context::get_hidden::<String>("api_token_abilities")
        .and_then(|abilities| serde_json::from_str::<Vec<String>>(&abilities).ok())
        .is_some_and(|abilities| grants(&abilities, ability))
}

/// Whether `abilities` include `ability`. The wildcard `*`, which tokens could hold before 2.1,
/// covers read scopes only: a write needs its scope named.
pub fn grants(abilities: &[String], ability: &str) -> bool {
    abilities
        .iter()
        .any(|granted| granted == ability || (granted == "*" && ability.ends_with(":read")))
}

/// Refuses the request unless it may use `scope`: the token holds it, the person still holds the
/// scope's permission on this site, and for a write, staff allow writing to its resource and the
/// person's role may write (Admin → Settings → API). The content's own rules are the handler's.
pub async fn require_scope(user: &User, scope: &str) -> laravel::Result<()> {
    if !token_can(scope) {
        return Err(laravel::abort_with(
            403,
            format!("This token doesn't have the {scope} scope."),
        ));
    }
    let Some(declared) = scopes::find(scope) else {
        return Err(laravel::abort_with(
            403,
            format!("The {scope} scope isn't offered on this site."),
        ));
    };
    if declared.writes() {
        let settings = ApiSettings::of_site().await?;
        if !settings.may_write(declared.resource()) {
            return Err(laravel::abort_with(
                403,
                format!(
                    "This site doesn't allow writing {} through the API.",
                    declared.resource()
                ),
            ));
        }
        if !settings.write_roles.contains(&user.role_here().await?) {
            return Err(laravel::abort_with(
                403,
                "Your role may no longer write through the API on this site.",
            ));
        }
    }
    if let Some(permission) = declared.permission
        && !user.can_do(permission).await?
    {
        return Err(laravel::abort_with(
            403,
            format!("Your role no longer allows the {scope} scope."),
        ));
    }
    Ok(())
}
