//! `Idempotency-Key` on `POST`: a client that sends the same key again within a day gets the first
//! answer back, marked `Idempotent-Replayed: true`, instead of a second page. The key is the
//! credential's own (a personal token, or an app's connection); reusing it for a different
//! request is refused.

use std::future::Future;

use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::support::fingerprint;

use crate::guard::{self, Credential};
use crate::models::IdempotencyKey;
use crate::tokens::say;

/// How long an answer is kept for retries.
pub const KEEP_HOURS: i64 = 24;

/// A claim still unanswered after this long belongs to a request that died (no request runs this
/// long), so the key may be used again.
const ABANDONED_MINUTES: i64 = 5;

/// What a write answers: its status, headers and JSON body, which a retry gets again.
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

impl Answer {
    pub fn new(status: u16, body: Value) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body,
        }
    }

    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_owned(), value.into()));
        self
    }

    pub fn into_response(self) -> laravel::Result<Response> {
        let mut response = Json(self.body).into_response().with_status(self.status);
        for (name, value) in self.headers {
            response = response.with_header(name, value);
        }
        Ok(response)
    }
}

/// Runs `write` once per `Idempotency-Key`, or answers as it did the first time.
pub async fn once<F, Fut>(request: &Request, body: &Value, write: F) -> laravel::Result<Response>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = laravel::Result<Answer>>,
{
    let (Some(key), Some(credential)) = (request.header("idempotency-key"), guard::credential()) else {
        return write().await?.into_response();
    };
    let key = key.trim().to_owned();
    if key.is_empty() || key.len() > 255 {
        return Err(laravel::abort_with(
            400,
            say("An Idempotency-Key is 1 to 255 characters.", &[]),
        ));
    }
    let print = fingerprint::sha256(format!("{} {}\n{body}", request.method(), request.path()));

    let earlier = sent_by(credential, &key).first().await?;
    if let Some(earlier) = earlier {
        let now = laravel::now();
        let expired = earlier.created_at <= now.minus(KEEP_HOURS.hours()).timestamp();
        let abandoned = earlier.status == 0 && earlier.created_at <= now.minus(ABANDONED_MINUTES.minutes()).timestamp();
        if expired || abandoned {
            earlier.delete().await?;
        } else if earlier.status == 0 {
            return Err(still_running());
        } else if earlier.fingerprint != print {
            return Err(laravel::abort_with(
                422,
                say(
                    "This Idempotency-Key was sent with a different request. Use a new key for each new request.",
                    &[],
                ),
            ));
        } else {
            return replay(&earlier);
        }
    }

    // Claimed before the work starts, so a retry sent meanwhile waits instead of writing again.
    let (token_id, oauth_connection_id) = match credential {
        Credential::Token(id) => (Some(id), None),
        Credential::App(id) => (None, Some(id)),
    };
    let claimed = create!(IdempotencyKey {
        token_id,
        oauth_connection_id,
        key: key.as_str(),
        fingerprint: print.as_str(),
        status: 0,
    })
    .await;
    let mut claim = match claimed {
        Ok(claim) => claim,
        // The same key, claimed by a request that arrived a moment earlier.
        Err(_) if sent_by(credential, &key).exists().await? => return Err(still_running()),
        Err(error) => return Err(error),
    };

    match write().await {
        Ok(answer) if (200..300).contains(&answer.status) => {
            let stored = json!({ "headers": answer.headers, "body": answer.body });
            update!(claim {
                status: i64::from(answer.status),
                response: Some(stored.to_string()),
            })
            .await?;
            answer.into_response()
        }
        // A failed write can be tried again with the same key.
        outcome => {
            claim.delete().await?;
            outcome?.into_response()
        }
    }
}

fn replay(earlier: &IdempotencyKey) -> laravel::Result<Response> {
    let stored: Value = serde_json::from_str(earlier.response.as_deref().unwrap_or("{}"))?;
    let headers: Vec<(String, String)> = serde_json::from_value(stored["headers"].clone()).unwrap_or_default();
    Answer {
        status: u16::try_from(earlier.status).unwrap_or(200),
        headers,
        body: stored["body"].clone(),
    }
    .header("idempotent-replayed", "true")
    .into_response()
}

/// Deletes the answers kept longer than [`KEEP_HOURS`]; `api:prune` runs it daily.
pub async fn prune() -> laravel::Result<u64> {
    let before = laravel::now().minus(KEEP_HOURS.hours()).timestamp();
    IdempotencyKey::query()
        .filter(IdempotencyKey::created_at.lt(before))
        .delete()
        .await
}

fn sent_by(credential: Credential, key: &str) -> laravel::db::Builder<IdempotencyKey> {
    let query = IdempotencyKey::query().filter(IdempotencyKey::key.eq(key));
    match credential {
        Credential::Token(id) => query.filter(IdempotencyKey::token_id.eq(Some(id))),
        Credential::App(id) => query.filter(IdempotencyKey::oauth_connection_id.eq(Some(id))),
    }
}

fn still_running() -> laravel::Error {
    laravel::abort_with(409, say("A request with this Idempotency-Key is still running.", &[]))
}
