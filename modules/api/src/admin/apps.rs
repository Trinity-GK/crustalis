//! Apps staff register for their site (Admin → Settings → API): a name, the exact addresses
//! sign-ins return to, and the scopes it may ask for. People then connect it on the consent
//! screen, and staff see who did. Removing an app disconnects everyone at once.

use std::collections::BTreeMap;

use laravel::inertia;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde::Serialize;
use ts_rs::TS;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;
use cms_module_oauth::flow::acceptable_redirect;
use cms_module_oauth::models::{OauthClient, OauthConnection};

use crate::scopes;
use crate::tokens::say;

/// How many connections the screen lists per app, most recent first.
const LISTED: u64 = 100;

#[laravel::input]
#[validate(authenticated)]
pub struct AppInput {
    #[validate(required, max_length(100))]
    name: String,
    #[serde(default)]
    #[validate(min_items(1), max_items(10), each(max_length(2000)))]
    redirect_uris: Vec<String>,
    #[serde(default)]
    #[validate(min_items(1), max_items(50), each(max_length(64)))]
    scopes: Vec<String>,
}

/// An app as staff see it, with the people who connected it.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ApiApp")]
#[serde(rename_all = "camelCase")]
pub struct Listed {
    id: u64,
    client_id: String,
    name: String,
    redirect_uris: Vec<String>,
    scopes: Vec<String>,
    registered_by: Option<String>,
    #[ts(type = "string")]
    created_at: laravel::time::Timestamp,
    connections: Vec<Connected>,
}

/// Someone who approved an app, and what they let it do.
#[derive(Debug, Serialize, TS)]
#[ts(export, rename = "ApiAppConnection")]
#[serde(rename_all = "camelCase")]
pub struct Connected {
    person: Option<String>,
    scopes: Vec<String>,
    #[ts(type = "string")]
    created_at: laravel::time::Timestamp,
    #[ts(type = "string | null")]
    last_used_at: Option<laravel::time::Timestamp>,
}

/// The apps registered for this site, newest first.
pub async fn listed() -> laravel::Result<Vec<Listed>> {
    let site = sites::current_id();
    let clients = OauthClient::query()
        .filter(OauthClient::site_id.eq(Some(site)))
        .order_by(OauthClient::id.desc())
        .get()
        .await?;
    let mut apps = Vec::new();
    for client in clients {
        let connections = OauthConnection::query()
            .filter(OauthConnection::oauth_client_id.eq(Some(client.id)))
            .filter(OauthConnection::site_id.eq(site))
            .order_by(OauthConnection::id.desc())
            .limit(LISTED)
            .get()
            .await?;
        let mut ids: Vec<u64> = connections.iter().map(|connection| connection.user_id).collect();
        ids.extend(client.registered_by);
        let people: BTreeMap<u64, String> = User::query()
            .filter(User::id.is_in(ids))
            .get()
            .await?
            .into_iter()
            .map(|user| (user.id, format!("{} <{}>", user.name, user.email)))
            .collect();
        apps.push(Listed {
            id: client.id,
            redirect_uris: client.redirects(),
            scopes: client.allowed_scopes().into_iter().map(str::to_owned).collect(),
            registered_by: client.registered_by.and_then(|id| people.get(&id).cloned()),
            created_at: client.created_at,
            connections: connections
                .into_iter()
                .map(|connection| Connected {
                    person: people.get(&connection.user_id).cloned(),
                    scopes: connection.scopes.split_whitespace().map(str::to_owned).collect(),
                    created_at: connection.created_at,
                    last_used_at: connection.last_used_at,
                })
                .collect(),
            client_id: client.client_id,
            name: client.name,
        });
    }
    Ok(apps)
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<AppInput>,
) -> laravel::Result<Redirect> {
    let (redirects, granted) = checked(&input)?;
    let client = create!(OauthClient {
        client_id: laravel::str::random(32),
        name: input.name.trim(),
        redirect_uris: serde_json::to_string(&redirects)?,
        site_id: Some(sites::current_id()),
        registered_by: Some(user.id),
        scopes: Some(granted.join(" ")),
    })
    .await?;

    Entry::new("api_app.registered", format!("Registered the app “{}”", client.name))
        .by(user.id)
        .on("app", client.id)
        .with(serde_json::json!({ "redirect_uris": redirects, "scopes": granted }))
        .record()
        .await;
    inertia::flash("toast", "App registered. Give its developers the client ID.")?;
    Ok(Redirect::back())
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut client: OauthClient,
    Valid(input): Valid<AppInput>,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(client.site_id == Some(sites::current_id()), 404)?;
    let (redirects, granted) = checked(&input)?;
    let before = serde_json::json!({ "name": client.name, "redirect_uris": client.redirects(), "scopes": client.allowed_scopes() });
    update!(client {
        name: input.name.trim(),
        redirect_uris: serde_json::to_string(&redirects)?,
        scopes: Some(granted.join(" ")),
    })
    .await?;

    // Connections keep what they hold, but scopes the app may no longer ask for stop working at
    // once (apps::authenticate).
    Entry::new("api_app.updated", format!("Changed the app “{}”", client.name))
        .by(user.id)
        .on("app", client.id)
        .with(serde_json::json!({ "before": before, "after": { "name": client.name, "redirect_uris": redirects, "scopes": granted } }))
        .record()
        .await;
    inertia::flash("toast", "App saved.")?;
    Ok(Redirect::back())
}

pub async fn destroy(Authenticated(user): Authenticated<User>, client: OauthClient) -> laravel::Result<Redirect> {
    laravel::abort_unless(client.site_id == Some(sites::current_id()), 404)?;
    let (id, name) = (client.id, client.name.clone());
    // Its connections and their tokens go with it.
    client.delete().await?;

    Entry::new("api_app.removed", format!("Removed the app “{name}”"))
        .by(user.id)
        .on("app", id)
        .record()
        .await;
    inertia::flash("toast", "App removed. Everyone who connected it is disconnected.")?;
    Ok(Redirect::back())
}

/// The redirect addresses and scopes, each acceptable and once, in the API's order of scopes.
fn checked(input: &AppInput) -> laravel::Result<(Vec<String>, Vec<&'static str>)> {
    let mut errors = InvalidInput::new();
    let mut redirects: Vec<String> = Vec::new();
    for uri in &input.redirect_uris {
        let uri = uri.trim();
        if !acceptable_redirect(uri) {
            errors.add(
                "redirect_uris",
                say(
                    ":uri can't be a redirect address: use https, http to localhost, or the app's own scheme, without a fragment.",
                    &[("uri", uri)],
                ),
            );
        } else if !redirects.iter().any(|known| known == uri) {
            redirects.push(uri.to_owned());
        }
    }
    let known = scopes::all(&laravel::config());
    if let Some(unknown) = input
        .scopes
        .iter()
        .find(|scope| !known.iter().any(|known| known.key == *scope))
    {
        errors.add(
            "scopes",
            say("There's no :scope scope on this site.", &[("scope", unknown)]),
        );
    }
    if !errors.is_empty() {
        return Err(errors.into());
    }
    let granted = known
        .iter()
        .filter(|scope| input.scopes.iter().any(|asked| asked == scope.key))
        .map(|scope| scope.key)
        .collect();
    Ok((redirects, granted))
}
