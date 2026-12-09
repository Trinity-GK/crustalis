use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;

use crate::models::PersonalAccessToken;
use cms_kernel::models::User;
use cms_kernel::support::fingerprint;

pub const TOKEN_PREFIX: &str = "cms_";

/// Authenticates `Authorization: Bearer cms_…` API requests against hashed personal access tokens.
/// Expired tokens and suspended users are refused; the token's abilities are kept in the request
/// context for handlers to check...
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

        if record.is_expired() {
            return Ok(None);
        }

        let Some(user) = User::find(record.user_id).await? else {
            return Ok(None);
        };

        if user.is_suspended() {
            return Ok(None);
        }

        laravel::context::add_hidden("api_token_abilities", record.abilities.clone());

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

/// Whether the token on the current API request grants `ability`, like `pages:read`.
pub fn token_can(ability: &str) -> bool {
    laravel::context::get_hidden::<String>("api_token_abilities")
        .and_then(|abilities| serde_json::from_str::<Vec<String>>(&abilities).ok())
        .is_some_and(|abilities| abilities.iter().any(|granted| granted == "*" || granted == ability))
}
