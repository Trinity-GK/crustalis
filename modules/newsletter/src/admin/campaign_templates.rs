//! `POST /admin/newsletter/campaigns/{campaign}/template`: keeps a campaign as a marketing template
//! of the email module, to start other campaigns from. A Markdown campaign is kept with its text in
//! its template, as one MJML document.

use laravel::inertia;
use laravel::prelude::*;

use super::campaign_mjml::as_mjml;
use crate::models::Campaign;
use cms_kernel::models::User;
use cms_kernel::support::i18n;
use cms_module_email::admin::templates::create_marketing;

#[laravel::input]
#[validate(authenticated)]
pub struct SaveAsTemplate {
    #[validate(required, max_length(120))]
    name: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    campaign: Campaign,
    Valid(input): Valid<SaveAsTemplate>,
) -> laravel::Result<Redirect> {
    let locale = campaign
        .locale
        .clone()
        .unwrap_or_else(|| i18n::locales().content_default());
    let mjml = match campaign.is_mjml() {
        true => campaign.body.clone(),
        false => {
            let key = campaign.template_key.as_deref().unwrap_or("newsletter");
            as_mjml(key, Some(&locale), &campaign.body).await?
        }
    };
    create_marketing(&user, input.name.trim(), &locale, &campaign.subject, &mjml).await?;
    inertia::flash("toast", "Saved as a template under Admin → Email.")?;

    Ok(Redirect::back())
}
