//! `PUT /settings/account-choices`: the switches modules offer on the profile page, such as the
//! newsletter (`AccountHooks::account_choices`).

use laravel::prelude::*;

use cms_kernel::models::User;
use cms_kernel::modules;

#[laravel::input]
#[validate(authenticated)]
pub struct AccountChoicesInput {
    /// The choices switched on (`<module>.<key>`); every other one offered is switched off.
    #[serde(default)]
    #[validate(max_items(20))]
    on: Vec<String>,
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<AccountChoicesInput>,
) -> laravel::Result<Redirect> {
    modules::set_account_choices(&user, &input.on, false).await?;

    Ok(Redirect::back().with("status", "Your choices are saved."))
}
