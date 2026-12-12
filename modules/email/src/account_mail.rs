//! The kernel's account emails (password reset, email confirmation, the two-factor alert, email
//! changed) in the site's email style, or as templates staff rewrite, as the site chooses under
//! Admin → Settings → Email. The kernel's mailer asks for them (`cms_kernel::support::core_mail`)
//! and sends its built-in version when this module is off, the site chose it, or rendering fails.

use laravel::model::create;

use crate::mjml::{self, Values};
use crate::models::{Kind, Template, Version};
use crate::{sending, starters, style};
use cms_kernel::modules::{escape, settings};
use cms_kernel::support::core_mail::{CoreMail, Restyled};
use cms_kernel::support::{i18n, sites};

/// `(key, name, has a link)` of the account emails.
pub const ACCOUNT_MAIL: &[(&str, &str, bool)] = &[
    ("core.reset-password", "Account: password reset", true),
    ("core.verify-email", "Account: email confirmation", true),
    ("core.two-factor-alert", "Account: two-factor alert", false),
    ("core.email-changed", "Account: email address changed", false),
];

/// What Settings → Email offers for them; the first is the default.
pub const CHOICES: &[(&str, &str)] = &[
    ("site", "Site style: the built-in wording in the site's email style"),
    ("editable", "Editable: templates under Admin → Email"),
    ("builtin", "Built-in: plain, as without this module"),
];

/// The subject every account email starts with: the kernel's, translated.
const SUBJECT: &str = "{{ subject }}";

/// Whether `key` names an account email, kept for the kernel.
pub fn is_account_key(key: &str) -> bool {
    key.starts_with("core.")
}

/// Whether the account email `key` must keep its link.
pub fn needs_link(key: &str) -> bool {
    ACCOUNT_MAIL.iter().any(|(account, _, link)| *account == key && *link)
}

/// `mail` as the site chose: `None` for the built-in one.
pub async fn restyle(mail: &CoreMail) -> laravel::Result<Option<Restyled>> {
    let Some(&(key, _, with_link)) = ACCOUNT_MAIL.iter().find(|(key, _, _)| *key == mail.key) else {
        return Ok(None);
    };
    sites::enter(mail.site_id);
    let settings = settings::of("email".to_owned()).await?;
    let saved = match settings.text("core_mail") {
        "builtin" => return Ok(None),
        "editable" => match Template::on_site().filter(Template::key.eq(key)).first().await? {
            Some(template) => template.for_locale(&mail.locale).await?,
            None => None,
        },
        _ => None,
    };
    let (subject, source) = match saved {
        Some(version) => (version.subject, mjml::with_preheader(&version.mjml, &version.preheader)),
        None => (
            SUBJECT.to_owned(),
            starters::account_mjml(settings.text("look"), with_link),
        ),
    };

    let style = style::current().await?;
    let values = mail.values.iter().fold(Values::new(), |values, (name, value)| {
        values.text(name.as_str(), value.as_str())
    });
    let rendered = sending::render_source(
        &mjml::apply_style(&source, &style),
        &mjml::apply_style(&subject, &style),
        &values,
    )
    .await?
    .map_err(|problem| laravel::Error::msg(format!("Email template “{key}”: {}", problem.message)))?;
    if let Some(url) = mail.values.get("url")
        && !rendered.html.contains(&escape(url))
    {
        return Err(laravel::Error::msg(format!(
            "Email template “{key}” leaves out the link"
        )));
    }
    if rendered.subject.is_empty() {
        return Err(laravel::Error::msg(format!("Email template “{key}” has no subject")));
    }

    Ok(Some(Restyled {
        subject: rendered.subject,
        html: rendered.html,
        text: rendered.text,
    }))
}

/// Adds the account email templates the current site doesn't have yet, in its look and default
/// language, while it has chosen to edit them. Deleting one sets it back to the site style.
pub async fn ensure_templates() -> laravel::Result<()> {
    let settings = settings::of("email".to_owned()).await?;
    if settings.text("core_mail") != "editable" {
        return Ok(());
    }
    let locale = i18n::locales().content_default();
    for (key, name, with_link) in ACCOUNT_MAIL {
        if Template::on_site().filter(Template::key.eq(*key)).count().await? > 0 {
            continue;
        }
        let template = create!(Template {
            key: *key,
            name: *name,
            kind: Kind::Transactional.as_str(),
        })
        .await?;
        create!(Version {
            template_id: template.id,
            locale: locale.as_str(),
            subject: SUBJECT,
            preheader: "",
            mjml: starters::account_mjml(settings.text("look"), *with_link),
            note: "Starter template",
            created_by: None::<u64>,
        })
        .await?;
    }
    Ok(())
}
