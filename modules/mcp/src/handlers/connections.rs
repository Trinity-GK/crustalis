//! Settings → AI assistants: the apps someone let in and the personal tokens they made, the
//! address to give an assistant, and revoking either.

use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::scopes::{self, READ};
use cms_kernel::models::{Permission, User};
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;
use cms_module_oauth::models::{OauthClient, OauthConnection};
use cms_module_oauth::tokens::{self, Kind};

pub const MAX_TOKENS: u64 = 10;

#[laravel::input]
#[validate(authenticated)]
pub struct NewToken {
    #[validate(required, max_length(100))]
    name: String,
    /// Whether the assistant may change things, not only read.
    #[serde(default)]
    write: bool,
    #[validate(required, min_value(1), max_value(365))]
    expires_in_days: i64,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Page> {
    let connections = OauthConnection::query()
        .filter(OauthConnection::user_id.eq(user.id) & OauthConnection::site_id.eq(sites::current_id()))
        .order_by(OauthConnection::id.desc())
        .get()
        .await?;
    let mut listed = Vec::new();
    // Only what works on this server: apps let into the API are listed with the API's tokens.
    for connection in connections.into_iter().filter(|connection| connection.holds(READ)) {
        let app = match connection.oauth_client_id {
            Some(id) => OauthClient::find(id).await?.map(|client| client.name),
            None => None,
        };
        listed.push(json!({ "connection": connection, "kind": if app.is_some() { "app" } else { "token" } }));
    }

    Ok(inertia::render(
        "settings/AiAssistants",
        props! {
            "connections" => listed,
            "serverUrl" => format!("{}/api/mcp", request.origin()),
            "isStaff" => user.can_do(Permission::AdminAccess).await?,
            "createdToken" => session.pull::<String>("mcp_token_created"),
        },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    Valid(input): Valid<NewToken>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(user.can_do(Permission::AdminAccess).await?, 403)?;
    // A token outlives the session, so it needs what the admin needs: a second factor.
    laravel::abort_if(user.owes_two_factor().await?, 403)?;
    let personal = OauthConnection::query()
        .filter(
            OauthConnection::user_id.eq(user.id)
                & OauthConnection::oauth_client_id.is_null()
                & OauthConnection::scopes.like("mcp:%"),
        )
        .count()
        .await?;
    if personal >= MAX_TOKENS {
        invalid!(name => format!("You can have at most {MAX_TOKENS} tokens. Revoke one first."));
    }

    let expires_at = laravel::now().plus(input.expires_in_days.days()).timestamp();
    let connection = create!(OauthConnection {
        user_id: user.id,
        site_id: sites::current_id(),
        name: &input.name,
        scopes: scopes::normalize(input.write),
        expires_at,
    })
    .await?;
    let token = tokens::issue(&connection, Kind::Personal, Some(expires_at)).await?;

    // Shown once, right after creation; only the hash is stored.
    session.flash("mcp_token_created", token);
    Entry::new(
        "mcp.token_created",
        format!("Created the AI assistant token “{}”", connection.name),
    )
    .by(user.id)
    .with(json!({ "scopes": connection.scopes, "expires_at": connection.expires_at }))
    .record()
    .await;
    inertia::flash("toast", "Token created.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    connection: OauthConnection,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(connection.user_id == user.id && connection.holds(READ), 404)?;

    Entry::new(
        "mcp.disconnected",
        format!("Disconnected the AI assistant “{}”", connection.name),
    )
    .by(user.id)
    .record()
    .await;
    connection.delete().await?;
    inertia::flash("toast", "Disconnected.")?;

    Ok(Redirect::back())
}
