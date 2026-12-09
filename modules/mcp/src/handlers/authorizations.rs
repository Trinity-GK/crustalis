//! The consent screen at `/oauth/authorize`: who's asking, for what, and where it goes back to;
//! then back to the app with a one-time code, or with `access_denied`.

use std::collections::HashMap;

use laravel::inertia::{self, props};
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::oauth::{Authorization, Code, Refusal};
use crate::tokens;
use cms_kernel::models::{Permission, User};
use cms_kernel::support::sites;

pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let query = request.uri().query().unwrap_or_default();
    let pairs: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    let asked: Authorization = serde_json::from_value(json!(pairs))?;
    if user.owes_two_factor().await? {
        return Ok(Redirect::to("/settings/two-factor")
            .with(
                "status",
                "Set up two-factor authentication before you connect an AI assistant.",
            )
            .into_response());
    }

    let client = match asked.check(&request).await? {
        Ok(client) => client,
        Err(Refusal::Redirect(url)) => return Ok(Redirect::to(url).into_response()),
        Err(Refusal::Page(problem)) => return Ok(refused(problem, None).into_response()),
    };
    if !user.can_do(Permission::AdminAccess).await? {
        let cancel = asked.back("access_denied", &request);
        return Ok(refused("Only staff can connect AI assistants to the CMS.", Some(cancel)).into_response());
    }

    let returns_to = url::Url::parse(&asked.redirect_uri)
        .ok()
        .map(|url| match url.host_str() {
            Some(host) => host.to_owned(),
            None => url.scheme().to_owned(),
        })
        .unwrap_or_default();

    Ok(inertia::render(
        "mcp/Authorize",
        props! {
            "app" => client.name,
            "returnsTo" => returns_to,
            "wantsWrite" => asked.scopes().contains(tokens::WRITE),
            "request" => asked,
            "problem" => Value::Null,
            "cancel" => Value::Null,
        },
    )
    .into_response())
}

fn refused(problem: &str, cancel: Option<String>) -> inertia::Page {
    inertia::render(
        "mcp/Authorize",
        props! { "problem" => cms_kernel::support::i18n::trans(problem), "cancel" => cancel },
    )
}

#[derive(Deserialize)]
struct Decision {
    #[serde(flatten)]
    request: Authorization,
    #[serde(default)]
    approve: bool,
    /// Whether the person lets the app make changes, when it asked to.
    #[serde(default)]
    write: bool,
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Response> {
    let decision: Decision = serde_json::from_slice(request.content().map(|bytes| bytes.as_ref()).unwrap_or_default())
        .map_err(|_| laravel::abort(400))?;
    let asked = &decision.request;

    let client = match asked.check(&request).await? {
        Ok(client) => client,
        Err(Refusal::Redirect(url)) => return leave(url),
        Err(Refusal::Page(_)) => return Err(laravel::abort(400)),
    };
    if !decision.approve || !user.can_do(Permission::AdminAccess).await? || user.owes_two_factor().await? {
        return leave(asked.back("access_denied", &request));
    }

    let scopes = match decision.write && asked.scopes().contains(tokens::WRITE) {
        true => tokens::normalize(tokens::WRITE),
        false => tokens::normalize(tokens::READ),
    };
    let code = Code {
        user_id: user.id,
        client: client.id,
        site_id: sites::current_id(),
        redirect_uri: asked.redirect_uri.clone(),
        challenge: asked.code_challenge.clone(),
        scopes,
    }
    .issue()
    .await?;

    leave(asked.redirect(vec![("code", code)], &request))
}

/// Leaves the site for the app's address (which may be another scheme or this computer).
fn leave(url: String) -> laravel::Result<Response> {
    Ok(inertia::location(url)?.into_response())
}
