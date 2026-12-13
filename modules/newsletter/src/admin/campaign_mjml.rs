//! `POST /admin/newsletter/campaign-mjml`: a campaign's template with its Markdown already in it,
//! as one MJML document. The editor asks for it when someone switches a campaign to MJML.

use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use cms_kernel::support::i18n;
use cms_module_email::mjml;
use cms_module_email::models::{Kind, Template};
use cms_module_pages::support::markdown;

#[laravel::input]
#[validate(authenticated)]
pub struct ToMjml {
    #[serde(default)]
    #[validate(max_length(80))]
    template: Option<String>,
    #[serde(default)]
    #[validate(max_length(100000))]
    body: Option<String>,
    #[serde(default)]
    #[validate(max_length(16))]
    locale: Option<String>,
}

pub async fn store(Valid(input): Valid<ToMjml>) -> laravel::Result<Json<Value>> {
    let template = input.template.as_deref().unwrap_or("newsletter");
    let mjml = as_mjml(
        template,
        input.locale.as_deref(),
        input.body.as_deref().unwrap_or_default(),
    )
    .await?;

    Ok(Json(json!({ "mjml": mjml })))
}

/// The marketing template `key` in `locale` (or the site's main language), its preview line kept,
/// with `body` as HTML where it has `{{ content }}`.
pub(crate) async fn as_mjml(key: &str, locale: Option<&str>, body: &str) -> laravel::Result<String> {
    let template = Template::on_site()
        .filter(Template::key.eq(key.trim()))
        .first()
        .await?
        .filter(|template| template.email_kind() == Kind::Marketing);
    let Some(template) = template else {
        invalid!(template => "Choose one of the site's marketing email templates.");
    };
    let locale = locale
        .map(str::trim)
        .filter(|locale| !locale.is_empty() && *locale != "all")
        .map_or_else(|| i18n::locales().content_default(), str::to_owned);
    let version = match template.for_locale(&locale).await? {
        Some(version) => version,
        None => invalid!(template => "This template has no version yet."),
    };

    Ok(mjml::fill_placeholder(
        &mjml::with_preheader(&version.mjml, &version.preheader),
        "content",
        &markdown::to_safe_html(body),
    ))
}
