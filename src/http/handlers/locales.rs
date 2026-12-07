use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::http::handlers::impersonations::IMPERSONATOR;
use crate::models::User;
use crate::support::i18n::{self, LocaleConfig};

#[laravel::input]
#[validate(anyone)]
pub struct ChangeLocale {
    #[validate(required, max_length(8))]
    locale: String,
}

/// Switches the interface language for this session and, for a signed-in user, remembers it for
/// their next visit and the email they're sent.
pub async fn update(
    session: Session,
    auth: Auth<User>,
    Valid(input): Valid<ChangeLocale>,
) -> laravel::Result<Redirect> {
    if !laravel::config().section::<LocaleConfig>().is_supported(&input.locale) {
        invalid!(locale => "That language isn't available.");
    }

    session.put(i18n::SESSION_KEY, &input.locale);

    // Someone viewing the site as a customer shouldn't change that customer's saved language...
    let impersonating = session.get::<serde_json::Value>(IMPERSONATOR).is_some();

    if !impersonating && let Some(mut user) = auth.user().await? {
        update!(user {
            locale: Some(input.locale.clone())
        })
        .await?;
    }

    Ok(Redirect::back())
}
