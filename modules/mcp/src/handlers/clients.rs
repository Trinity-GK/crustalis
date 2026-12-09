//! RFC 7591: an app registers its name and redirect addresses and gets a client id.

use laravel::model::create;
use laravel::prelude::*;
use serde::Deserialize;
use serde_json::json;

use crate::models::McpClient;
use crate::oauth::{acceptable_redirect, error};

const MAX_REDIRECTS: usize = 5;

#[derive(Deserialize)]
struct Registration {
    #[serde(default)]
    redirect_uris: Vec<String>,
    client_name: Option<String>,
    token_endpoint_auth_method: Option<String>,
}

pub async fn store(request: Request) -> laravel::Result<Response> {
    let body = request.content().map(|bytes| bytes.as_ref()).unwrap_or_default();
    let Ok(registration) = serde_json::from_slice::<Registration>(body) else {
        return Ok(error(
            400,
            "invalid_client_metadata",
            "The registration must be a JSON object with redirect_uris.",
        ));
    };
    if registration
        .token_endpoint_auth_method
        .as_deref()
        .is_some_and(|method| method != "none")
    {
        return Ok(error(
            400,
            "invalid_client_metadata",
            "Only public clients (token_endpoint_auth_method \"none\") can register.",
        ));
    }
    if registration.redirect_uris.is_empty() || registration.redirect_uris.len() > MAX_REDIRECTS {
        return Ok(error(
            400,
            "invalid_redirect_uri",
            &format!("Give between 1 and {MAX_REDIRECTS} redirect_uris."),
        ));
    }
    if let Some(bad) = registration.redirect_uris.iter().find(|uri| !acceptable_redirect(uri)) {
        return Ok(error(
            400,
            "invalid_redirect_uri",
            &format!(
                "{bad} can't be a redirect address: use https, http on localhost, or an app's own scheme, without a fragment."
            ),
        ));
    }

    let name: String = registration
        .client_name
        .unwrap_or_default()
        .chars()
        .filter(|character| !character.is_control())
        .take(100)
        .collect::<String>()
        .trim()
        .to_owned();
    let name = if name.is_empty() {
        "AI assistant".to_owned()
    } else {
        name
    };

    let client = create!(McpClient {
        client_id: laravel::str::random(32),
        name: &name,
        redirect_uris: serde_json::to_string(&registration.redirect_uris)?,
    })
    .await?;

    Ok(Json(json!({
        "client_id": client.client_id,
        "client_id_issued_at": client.created_at.as_second(),
        "client_name": client.name,
        "redirect_uris": client.redirects(),
        "token_endpoint_auth_method": "none",
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
    }))
    .with_status(201))
}
