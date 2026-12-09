//! Issuing and checking the module's tokens. Only SHA-256 hashes are stored; a token is shown to
//! its owner (or handed to the app) once.

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{McpClient, McpConnection, McpToken};
use cms_kernel::models::User;
use cms_kernel::support::{fingerprint, sites};

pub const READ: &str = "mcp:read";
pub const WRITE: &str = "mcp:write";
pub const SCOPES: [&str; 2] = [READ, WRITE];

pub const ACCESS_MINUTES: i64 = 60;
pub const REFRESH_DAYS: i64 = 30;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Access,
    Refresh,
    Personal,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Access => "access",
            Kind::Refresh => "refresh",
            Kind::Personal => "personal",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Kind::Access => "cms_mcp_a_",
            Kind::Refresh => "cms_mcp_r_",
            Kind::Personal => "cms_mcp_p_",
        }
    }
}

/// Keeps the scopes this server knows, in a fixed order; asking to write includes reading.
pub fn normalize(scopes: &str) -> String {
    let asked: Vec<&str> = scopes.split_whitespace().collect();
    let write = asked.contains(&WRITE);
    match write {
        true => format!("{READ} {WRITE}"),
        false => READ.to_owned(),
    }
}

/// A new token of `kind` for `connection`, which lasts until `expires_at`.
pub async fn issue(connection: &McpConnection, kind: Kind, expires_at: Option<Timestamp>) -> laravel::Result<String> {
    let token = format!("{}{}", kind.prefix(), laravel::str::random(48));
    create!(McpToken {
        mcp_connection_id: connection.id,
        kind: kind.as_str(),
        token_hash: fingerprint::sha256(&token),
        expires_at,
    })
    .await?;
    Ok(token)
}

/// An access and a refresh token for an app's connection, as the token endpoint hands them out.
pub async fn pair(connection: &McpConnection) -> laravel::Result<(String, String)> {
    let access = issue(
        connection,
        Kind::Access,
        Some(laravel::now().plus(ACCESS_MINUTES.minutes()).timestamp()),
    )
    .await?;
    let refresh = issue(
        connection,
        Kind::Refresh,
        Some(laravel::now().plus(REFRESH_DAYS.days()).timestamp()),
    )
    .await?;
    Ok((access, refresh))
}

/// The stored token for `token` of one of `kinds`, if it exists.
pub async fn find(token: &str, kinds: &[Kind]) -> laravel::Result<Option<McpToken>> {
    let Some(record) = McpToken::first_where(McpToken::token_hash.eq(fingerprint::sha256(token))).await? else {
        return Ok(None);
    };
    Ok(kinds.iter().any(|kind| kind.as_str() == record.kind).then_some(record))
}

/// Who a request's bearer token acts for: someone who may still use the CMS this way.
pub struct Access {
    pub user: User,
    pub connection: McpConnection,
}

/// Checks an access or personal token: not expired, its connection still there and made on this
/// site (tokens are for one site's server only), its owner neither suspended nor owing two-factor
/// authentication.
pub async fn authenticate(token: &str) -> laravel::Result<Option<Access>> {
    let Some(record) = find(token, &[Kind::Access, Kind::Personal]).await? else {
        return Ok(None);
    };
    if record.is_expired() {
        return Ok(None);
    }
    let Some(mut connection) = McpConnection::find(record.mcp_connection_id).await? else {
        return Ok(None);
    };
    if connection.is_expired() || connection.site_id != sites::current_id() {
        return Ok(None);
    }
    let Some(user) = User::find(connection.user_id).await? else {
        return Ok(None);
    };
    if user.is_suspended() || user.owes_two_factor().await? {
        return Ok(None);
    }

    // At most once a minute, so a busy assistant doesn't write on every call.
    let stale = connection
        .last_used_at
        .is_none_or(|used| laravel::now().timestamp().as_second() - used.as_second() > 60);
    if stale {
        update!(connection {
            last_used_at: laravel::now()
        })
        .await?;
    }

    Ok(Some(Access { user, connection }))
}

/// Ends every connection someone has: their password changed, so whatever was let in under the
/// old one may be in the wrong hands.
pub async fn revoke_all(user_id: u64) -> laravel::Result<u64> {
    McpConnection::query()
        .filter(McpConnection::user_id.eq(user_id))
        .delete()
        .await
}

/// Deletes what can't be used any more: expired tokens and connections, and apps that registered
/// over a day ago but nobody connected. A used refresh token stays until it expires, so its reuse
/// is still noticed. Returns how many tokens, connections and apps went.
pub async fn prune() -> laravel::Result<(u64, u64, u64)> {
    let now = laravel::now().timestamp();
    let tokens = McpToken::query().filter(McpToken::expires_at.lt(now)).delete().await?;
    let connections = McpConnection::query()
        .filter(McpConnection::expires_at.lt(now))
        .delete()
        .await?;

    let connected: Vec<u64> = McpConnection::query()
        .get()
        .await?
        .into_iter()
        .filter_map(|connection| connection.mcp_client_id)
        .collect();
    let clients = McpClient::query()
        .filter(McpClient::created_at.lt(laravel::now().minus(1.days()).timestamp()))
        .filter(McpClient::id.is_not_in(connected))
        .delete()
        .await?;

    Ok((tokens, connections, clients))
}
