//! The token endpoint: trades a code (with its PKCE verifier) or a refresh token for new tokens.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::flow::{Code, error, fields, issued, resource_path};
use crate::models::{OauthClient, OauthConnection};
use crate::tokens::{self, Kind};
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;

pub async fn store(request: Request) -> laravel::Result<Response> {
    let fields = fields(&request);
    let get = |key: &str| fields.get(key).map(String::as_str).unwrap_or_default();

    match get("grant_type") {
        "authorization_code" => {
            let resource = fields.get("resource").map(|asked| resource_path(asked, &request));
            exchange(
                get("code"),
                get("redirect_uri"),
                get("client_id"),
                get("code_verifier"),
                resource,
            )
            .await
        }
        "refresh_token" => refresh(get("refresh_token"), get("client_id")).await,
        _ => Ok(error(
            400,
            "unsupported_grant_type",
            "Use authorization_code or refresh_token.",
        )),
    }
}

/// `resource`: the path of the server the app says the tokens are for, if it says (`None` inside
/// when it named another site's).
async fn exchange(
    code: &str,
    redirect_uri: &str,
    client_id: &str,
    verifier: &str,
    resource: Option<Option<String>>,
) -> laravel::Result<Response> {
    let Some(stored) = Code::redeem(code).await? else {
        return Ok(error(400, "invalid_grant", "The code is unknown, used or expired."));
    };
    if resource.is_some_and(|asked| asked.as_deref() != Some(stored.resource.as_str())) {
        return Ok(error(400, "invalid_target", "The code was issued for another server."));
    }
    let Some(mut client) = OauthClient::first_where(OauthClient::client_id.eq(client_id)).await? else {
        return Ok(error(400, "invalid_grant", "The code was issued to another app."));
    };
    if client.id != stored.client || stored.redirect_uri != redirect_uri || stored.site_id != sites::current_id() {
        return Ok(error(
            400,
            "invalid_grant",
            "The code was issued to another app, address or site.",
        ));
    }
    if !stored.verified_by(verifier) {
        return Ok(error(400, "invalid_grant", "The code verifier doesn't match."));
    }
    let Some(user) = User::find(stored.user_id).await?.filter(|user| !user.is_suspended()) else {
        return Ok(error(400, "invalid_grant", "The account can't be used."));
    };

    let existing = OauthConnection::first_where(
        OauthConnection::user_id.eq(user.id)
            & OauthConnection::oauth_client_id.eq(client.id)
            & OauthConnection::site_id.eq(stored.site_id),
    )
    .await?;
    let connection = match existing {
        Some(mut connection) => {
            update!(connection {
                scopes: &stored.scopes,
                name: &client.name
            })
            .await?;
            connection
        }
        None => {
            create!(OauthConnection {
                user_id: user.id,
                oauth_client_id: client.id,
                site_id: stored.site_id,
                name: &client.name,
                scopes: &stored.scopes,
            })
            .await?
        }
    };
    update!(client {
        last_used_at: laravel::now()
    })
    .await?;

    Entry::new("oauth.connected", format!("Connected the app “{}”", client.name))
        .by(user.id)
        .with(json!({ "scopes": connection.scopes }))
        .record()
        .await;

    issued(&connection).await
}

async fn refresh(token: &str, client_id: &str) -> laravel::Result<Response> {
    let Some(record) = tokens::find(token, &[Kind::Refresh]).await? else {
        return Ok(error(400, "invalid_grant", "The refresh token is unknown."));
    };
    let Some(connection) = OauthConnection::find(record.oauth_connection_id).await? else {
        return Ok(error(400, "invalid_grant", "The connection was revoked."));
    };
    let client = match connection.oauth_client_id {
        Some(id) => OauthClient::find(id).await?,
        None => None,
    };
    if client.is_none_or(|client| client.client_id != client_id) || connection.site_id != sites::current_id() {
        return Ok(error(
            400,
            "invalid_grant",
            "The refresh token belongs to another app or site.",
        ));
    }
    if record.is_expired() || connection.is_expired() {
        return Ok(error(400, "invalid_grant", "The refresh token expired."));
    }
    if User::find(connection.user_id)
        .await?
        .is_none_or(|user| user.is_suspended())
    {
        return Ok(error(400, "invalid_grant", "The account can't be used."));
    }

    // A refresh token works once. Claiming it is one conditional write, so of two requests at the
    // same moment only one wins; seeing it again means it was copied: end the connection.
    let claimed = db::table("oauth_tokens")
        .filter(db::col("id").eq(record.id))
        .filter(db::col("used_at").is_null())
        .update(db::values! { used_at: laravel::now().timestamp() })
        .await?;
    if claimed == 0 {
        Entry::new(
            "oauth.token_reused",
            format!("Disconnected “{}”: a refresh token was used twice", connection.name),
        )
        .by(connection.user_id)
        .record()
        .await;
        connection.delete().await?;
        return Ok(error(400, "invalid_grant", "The refresh token was already used."));
    }

    issued(&connection).await
}
