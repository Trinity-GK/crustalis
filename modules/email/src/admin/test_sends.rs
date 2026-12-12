//! A test of a template's saved version to the staff member's own address, with sample values.

use std::collections::BTreeMap;

use laravel::inertia;
use laravel::prelude::*;

use crate::mjml::{self, Values};
use crate::models::Template;
use crate::sending::{self, Outgoing};
use cms_kernel::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct TestInput {
    #[validate(required, max_length(16))]
    locale: String,
    #[serde(default)]
    values: BTreeMap<String, String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    template: Template,
    Valid(input): Valid<TestInput>,
) -> laravel::Result<Redirect> {
    let version = template
        .for_locale(&input.locale)
        .await?
        .ok_or_else(|| laravel::abort(404))?;
    let mut values = Values::new().text("unsubscribe_url", "#");
    for name in mjml::variables(&format!("{}{}", version.subject, version.mjml)) {
        let sample = input
            .values
            .get(&name)
            .filter(|value| !value.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("[{name}]"));
        if name != "unsubscribe_url" {
            values = values.text(name, sample);
        }
    }

    let sent = sending::send(Outgoing {
        to: user.email.clone(),
        user_id: Some(user.id),
        template: template.key.clone(),
        locale: input.locale,
        values,
        source: "test".to_owned(),
        ..Outgoing::default()
    })
    .await;
    let sent = match sent {
        Ok(sent) => sent,
        Err(error) if error.to_string() == sending::NO_POSTAL_ADDRESS => {
            inertia::flash("toast", sending::NO_POSTAL_ADDRESS)?;
            return Ok(Redirect::back());
        }
        Err(error) => return Err(error),
    };
    inertia::flash(
        "toast",
        match sent.status.as_str() {
            "suppressed" => "Not sent: your address is on the suppression list.",
            _ => "Test sent to your email address.",
        },
    )?;

    Ok(Redirect::back())
}
