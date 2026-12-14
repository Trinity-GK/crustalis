//! Staff revoking someone's token from Admin → Settings → API, such as one that leaked.

use laravel::inertia;
use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::sites;

use crate::models::PersonalAccessToken;

pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    token: PersonalAccessToken,
) -> laravel::Result<Redirect> {
    // Only a person's token that works on this site (one made before 2.1 works on every site);
    // integrations have their own screen.
    laravel::abort_unless(token.serves_site(sites::current_id()) && !token.is_integration(), 404)?;

    let (id, name, owner) = (token.id, token.name.clone(), token.user_id);
    token.delete().await?;

    Entry::new("api_token.revoked", format!("Revoked someone's API token “{name}”"))
        .by(user.id)
        .on("token", id)
        .with(serde_json::json!({ "owner": owner }))
        .record()
        .await;
    inertia::flash("toast", "Token revoked.")?;

    Ok(Redirect::back())
}
