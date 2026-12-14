//! A module's own API endpoint: `POST /api/v1/examples/announcements` sends an announcement to the
//! public `/examples` page, as Admin → Examples → Events does. The module declares the
//! `examples:announce` scope (`ApiHooks`), so a token, an app someone connected or an integration
//! can hold it only once staff let the API write to `examples` (Admin → Settings → API), and it
//! works only while its owner (for an integration, its role) may announce. Registered with
//! `cms_module_api::v1`, it gets the API's write checks for free: the site's write limits, and
//! refusing pages on websites staff didn't list.

use laravel::prelude::*;
use serde_json::{Value, json};

use cms_kernel::models::User;
use cms_module_api::guard::require_scope;
use cms_module_api::scopes::Scope;

use crate::{ANNOUNCE, ExampleAnnouncement};

pub const SCOPES: &[Scope] = &[Scope {
    key: "examples:announce",
    title: "Send example announcements",
    description: "Announce on the public examples page, as Admin → Examples does.",
    permission: Some(ANNOUNCE),
}];

#[laravel::input]
#[validate(authenticated)]
pub struct NewAnnouncement {
    #[validate(required, max_length(200))]
    text: String,
}

pub async fn announce(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewAnnouncement>,
) -> laravel::Result<Json<Value>> {
    require_scope(&user, "examples:announce").await?;

    ExampleAnnouncement {
        text: input.text.clone(),
    }
    .dispatch()
    .await?;

    Ok(Json(json!({ "sent": input.text })))
}
