//! The apps someone connected to the API on this site, under Settings → API tokens, where they
//! disconnect them.

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;
use cms_module_oauth::models::OauthConnection;

use crate::apps::is_api_connection;
use crate::scopes;

/// An app as the person who connected it sees it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ConnectedApp")]
#[serde(rename_all = "camelCase")]
pub struct ConnectedApp {
    id: u64,
    name: String,
    scopes: Vec<String>,
    #[ts(type = "string")]
    created_at: laravel::time::Timestamp,
    #[ts(type = "string | null")]
    last_used_at: Option<laravel::time::Timestamp>,
}

/// `user`'s app connections to the API on this site, newest first.
pub async fn of(user: &User) -> laravel::Result<Vec<ConnectedApp>> {
    let known = scopes::all(&laravel::config());
    Ok(OauthConnection::query()
        .filter(OauthConnection::user_id.eq(user.id))
        .filter(OauthConnection::site_id.eq(sites::current_id()))
        .filter(OauthConnection::oauth_client_id.is_not_null())
        .order_by(OauthConnection::id.desc())
        .get()
        .await?
        .into_iter()
        .filter(|connection| is_api_connection(connection, &known))
        .map(|connection| ConnectedApp {
            id: connection.id,
            scopes: connection
                .scopes
                .split_whitespace()
                .filter(|scope| known.iter().any(|known| known.key == *scope))
                .map(str::to_owned)
                .collect(),
            created_at: connection.created_at,
            last_used_at: connection.last_used_at,
            name: connection.name,
        })
        .collect())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    connection: OauthConnection,
) -> laravel::Result<Redirect> {
    let known = scopes::all(&laravel::config());
    laravel::abort_unless(
        connection.user_id == user.id && connection.oauth_client_id.is_some() && is_api_connection(&connection, &known),
        404,
    )?;
    let (id, name) = (connection.id, connection.name.clone());
    connection.delete().await?;

    Entry::new("api_app.disconnected", format!("Disconnected the app “{name}”"))
        .by(user.id)
        .on("connection", id)
        .record()
        .await;
    Ok(Redirect::back().with("status", "App disconnected."))
}
