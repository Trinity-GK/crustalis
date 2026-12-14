//! Disconnecting everyone from an app at once (Admin → Settings → API), such as one that leaked or
//! misbehaves, while keeping it registered: people can approve it again.

use laravel::inertia;
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;
use cms_module_oauth::models::{OauthClient, OauthConnection};

pub async fn destroy(Authenticated(user): Authenticated<User>, client: OauthClient) -> laravel::Result<Redirect> {
    laravel::abort_unless(client.site_id == Some(sites::current_id()), 404)?;
    let ended = OauthConnection::query()
        .filter(OauthConnection::oauth_client_id.eq(Some(client.id)))
        .delete()
        .await?;

    Entry::new(
        "api_app.disconnected_all",
        format!("Disconnected everyone from the app “{}”", client.name),
    )
    .by(user.id)
    .on("app", client.id)
    .with(serde_json::json!({ "connections": ended }))
    .record()
    .await;
    inertia::flash("toast", "Everyone is disconnected from the app.")?;
    Ok(Redirect::back())
}
