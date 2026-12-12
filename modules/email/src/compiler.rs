//! Compiling MJML with the installation's compiler (Admin → Email → MJML compiler): the built-in
//! `mrml`, or the official MJML API, which supports every MJML component. Placeholders are filled
//! after compiling, so the same source always compiles to the same HTML: the API's answers are
//! cached by the source's hash, and a campaign calls it once, not once per email. When the API
//! can't be reached, the built-in compiler takes over.

use laravel::cache;
use laravel::http::client;
use laravel::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::mjml::{self, Problem};
use crate::models::CompilerSettings;

pub const API: &str = "https://api.mjml.io/v1/render";

/// `source` as HTML, or what's wrong with it.
pub async fn compile(source: &str) -> laravel::Result<Result<String, Problem>> {
    let api = CompilerSettings::current().await?.and_then(|settings| settings.api());
    let Some((app_id, secret)) = api else {
        return Ok(mjml::compile(source));
    };
    let key = format!("email:mjml:{}", hex::encode(Sha256::digest(source.as_bytes())));
    if let Some(html) = cache::get::<String>(&key).await? {
        return Ok(Ok(html));
    }
    match through_api(source, &app_id, &secret).await {
        Answer::Html(html) => {
            cache::put(&key, html.as_str(), 30.days()).await?;
            Ok(Ok(html))
        }
        Answer::Refused(problem) => Ok(Err(problem)),
        Answer::Unreachable(reason) => {
            tracing::warn!("MJML API unreachable, compiling with the built-in compiler: {reason}");
            Ok(mjml::compile(source))
        }
    }
}

/// What the MJML API said about a source.
pub enum Answer {
    Html(String),
    /// The source, or the application id and secret, are wrong.
    Refused(Problem),
    /// No answer worth trusting: a network error, a timeout or a server error.
    Unreachable(String),
}

pub async fn through_api(source: &str, app_id: &str, secret: &str) -> Answer {
    let response = match client::post(API)
        .basic_auth(app_id, secret)
        .json(json!({ "mjml": source, "validationLevel": "strict" }))
        .timeout(10.seconds())
        .await
    {
        Ok(response) => response,
        Err(error) => return Answer::Unreachable(error.to_string()),
    };
    let body: Value = serde_json::from_str(&response.text()).unwrap_or(Value::Null);
    if response.status() == 401 || response.status() == 403 {
        return Answer::Refused(Problem {
            line: None,
            message: "The MJML API refused the application id and secret.".to_owned(),
        });
    }
    if response.status().as_u16() >= 500 || response.status() == 429 {
        return Answer::Unreachable(format!("status {}", response.status()));
    }
    if let Some(error) = body["errors"].as_array().and_then(|errors| errors.first()) {
        return Answer::Refused(Problem {
            line: error["line"].as_u64().map(|line| line as usize),
            message: error["message"]
                .as_str()
                .unwrap_or("The MJML API refused this MJML.")
                .to_owned(),
        });
    }
    match body["html"].as_str() {
        Some(html) if response.successful() => Answer::Html(html.to_owned()),
        _ => Answer::Refused(Problem {
            line: None,
            message: body["message"]
                .as_str()
                .unwrap_or("The MJML API refused this MJML.")
                .to_owned(),
        }),
    }
}
