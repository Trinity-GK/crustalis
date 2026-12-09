//! "Send a test": queues a `ping` delivery to one webhook, so its receiver can be checked.

use laravel::inertia;
use laravel::prelude::*;
use serde_json::json;

use crate::delivery as webhooks;
use crate::models::Webhook;

pub async fn store(webhook: Webhook) -> laravel::Result<Redirect> {
    webhooks::deliver(webhook, "ping", json!({ "message": "A test delivery from the CMS." })).await?;

    inertia::flash("toast", "Test delivery sent. Its result shows here in a moment.")?;

    Ok(Redirect::back())
}
