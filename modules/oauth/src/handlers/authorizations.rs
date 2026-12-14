//! The consent screen at `/oauth/authorize`: who's asking, for what, and where it goes back to;
//! then back to the app with a one-time code, or with `access_denied`. The server the app asks
//! for (`OauthHooks`) says what the person may let it do.

use std::collections::HashMap;

use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::flow::{Authorization, Code, Refusal};
use cms_kernel::models::User;
use cms_kernel::support::sites;

pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let query = request.uri().query().unwrap_or_default();
    let pairs: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    let asked: Authorization = serde_json::from_value(json!(pairs))?;
    if user.owes_two_factor().await? {
        return Ok(Redirect::to("/settings/two-factor")
            .with("status", "Set up two-factor authentication before you connect an app.")
            .into_response());
    }

    let (client, server) = match asked.check(&request).await? {
        Ok(found) => found,
        Err(Refusal::Redirect(url)) => return Ok(Redirect::to(url).into_response()),
        Err(Refusal::Page(problem)) => return Ok(refused(problem, None).into_response()),
    };
    let consent = match server.oauth_consent(&client, &user, &asked.asked()).await? {
        Ok(consent) => consent,
        Err(problem) => {
            let cancel = asked.back("access_denied", &request);
            return Ok(refused(problem, Some(cancel)).into_response());
        }
    };

    let returns_to = url::Url::parse(&asked.redirect_uri)
        .ok()
        .map(|url| match url.host_str() {
            Some(host) => host.to_owned(),
            None => url.scheme().to_owned(),
        })
        .unwrap_or_default();

    Ok(inertia::render(
        "oauth/Authorize",
        props! {
            "registered" => client.is_registered(),
            "app" => client.name,
            "returnsTo" => returns_to,
            "consent" => consent,
            "request" => asked,
            "problem" => Value::Null,
            "cancel" => Value::Null,
        },
    )
    .into_response())
}

fn refused(problem: &str, cancel: Option<String>) -> inertia::Page {
    inertia::render(
        "oauth/Authorize",
        props! { "problem" => cms_kernel::support::i18n::trans(problem), "cancel" => cancel },
    )
}

#[derive(Deserialize)]
struct Decision {
    #[serde(flatten)]
    request: Authorization,
    #[serde(default)]
    approve: bool,
    /// The optional scopes the person ticked, such as making changes.
    #[serde(default)]
    allowed: Vec<String>,
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let decision: Decision = serde_json::from_slice(request.content().map(|bytes| bytes.as_ref()).unwrap_or_default())
        .map_err(|_| laravel::abort(400))?;
    let asked = &decision.request;

    let (client, server) = match asked.check(&request).await? {
        Ok(found) => found,
        Err(Refusal::Redirect(url)) => return leave(url),
        Err(Refusal::Page(_)) => return Err(laravel::abort(400)),
    };
    // Asked again, not taken from the form: what the person may grant can have changed.
    let consent = server.oauth_consent(&client, &user, &asked.asked()).await?;
    let Ok(consent) = consent.map_err(|_| ()) else {
        return leave(asked.back("access_denied", &request));
    };
    if !decision.approve || user.owes_two_factor().await? {
        return leave(asked.back("access_denied", &request));
    }

    let scopes: Vec<&str> = consent
        .scopes
        .iter()
        .filter(|scope| !scope.optional || decision.allowed.iter().any(|allowed| allowed == scope.key))
        .map(|scope| scope.key)
        .collect();
    // Nothing granted (only optional scopes, none ticked) is a refusal, not a connection that can't
    // do anything.
    if scopes.is_empty() {
        return leave(asked.back("access_denied", &request));
    }
    let code = Code {
        user_id: user.id,
        client: client.id,
        site_id: sites::current_id(),
        resource: server.oauth_resource().to_owned(),
        redirect_uri: asked.redirect_uri.clone(),
        challenge: asked.code_challenge.clone(),
        scopes: scopes.join(" "),
    }
    .issue()
    .await?;

    leave(asked.redirect(vec![("code", code)], &request))
}

/// Leaves the site for the app's address (which may be another scheme or this computer).
fn leave(url: String) -> laravel::Result<Response> {
    Ok(inertia::location(url)?.into_response())
}
