//! Templates: listed, written in MJML with a live preview beside it, and saved as a new version in
//! one language each time.

use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::{Validate, invalid};
use serde::Serialize;
use ts_rs::TS;

use crate::mjml;
use crate::models::{Kind, Template, Version};
use crate::{account_mail, starters, style};
use cms_kernel::http::precognition;
use cms_kernel::models::User;
use cms_kernel::modules::settings;
use cms_kernel::support::i18n;

#[laravel::input]
#[validate(authenticated)]
pub struct TemplateInput {
    /// Fixed once created: senders find the template by it.
    #[serde(default)]
    #[validate(max_length(64))]
    pub(crate) key: String,
    #[validate(required, max_length(120))]
    pub(crate) name: String,
    #[validate(required, one_of("transactional", "marketing"))]
    pub(crate) kind: String,
    #[validate(required, max_length(16))]
    pub(crate) locale: String,
    #[validate(required, max_length(200))]
    pub(crate) subject: String,
    #[validate(max_length(200))]
    pub(crate) preheader: Option<String>,
    #[validate(required, max_length(262144))]
    pub(crate) mjml: String,
    #[validate(max_length(200))]
    pub(crate) note: Option<String>,
}

#[laravel::query]
pub struct LocaleQuery {
    #[default]
    locale: String,
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmailTemplateRow {
    id: u64,
    key: String,
    name: String,
    kind: String,
    languages: Vec<String>,
    #[ts(type = "string")]
    updated_at: laravel::time::Timestamp,
}

/// What the editor opens with: the newest version in a language, or a starter for a new template.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct EmailDraft {
    locale: String,
    subject: String,
    preheader: String,
    mjml: String,
}

impl From<Version> for EmailDraft {
    fn from(version: Version) -> Self {
        Self {
            locale: version.locale,
            subject: version.subject,
            preheader: version.preheader,
            mjml: version.mjml,
        }
    }
}

#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct EmailVersionRow {
    id: u64,
    note: String,
    author: Option<String>,
    #[ts(type = "string")]
    created_at: laravel::time::Timestamp,
}

pub async fn index() -> laravel::Result<Page> {
    starters::ensure_for_site().await?;
    account_mail::ensure_templates().await?;

    let mut rows = Vec::new();
    for template in Template::on_site().order_by(Template::name.asc()).get().await? {
        let mut languages: Vec<String> = Version::query()
            .filter(Version::template_id.eq(template.id))
            .get()
            .await?
            .into_iter()
            .map(|version| version.locale)
            .collect();
        languages.sort();
        languages.dedup();
        rows.push(EmailTemplateRow {
            id: template.id,
            key: template.key,
            name: template.name,
            kind: template.kind,
            languages,
            updated_at: template.updated_at,
        });
    }

    Ok(inertia::render("admin/email/Templates", props! { "templates" => rows }))
}

pub async fn create() -> laravel::Result<Page> {
    let look = settings::of("email".to_owned()).await?.text("look").to_owned();
    let draft = EmailDraft {
        locale: i18n::locales().content_default(),
        subject: starters::subject("message").to_owned(),
        preheader: String::new(),
        mjml: starters::mjml(&look, "message"),
    };

    editor(None, draft, Vec::new()).await
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    precognition::Form(input): precognition::Form<TemplateInput>,
) -> laravel::Result<Redirect> {
    let template = save(&user, None, &input).await?;
    inertia::flash("toast", "Template saved.")?;

    Ok(redirect!(edit, &template))
}

/// Creates a template (`existing` is `None`) or saves a new version of one, from `input`, which
/// has passed its rules; the handlers and the AI tool both use it.
pub(crate) async fn save(user: &User, existing: Option<Template>, input: &TemplateInput) -> laravel::Result<Template> {
    let template = match existing {
        Some(mut template) => {
            check(input, &template.key).await?;
            laravel::model::update!(template {
                name: input.name.trim(),
                kind: input.kind.as_str(),
            })
            .await?;
            save_version(user, &template, input).await?;
            super::record(
                user,
                "email.template_updated",
                format!("Saved email template “{}”", template.name),
                &template,
            )
            .await;
            template
        }
        None => {
            let key = input.key.trim().to_owned();
            if !is_key(&key) {
                invalid!(key => "Use 2 to 64 lowercase letters, digits, dashes and dots, starting with a letter.");
            }
            if Template::on_site()
                .filter(Template::key.eq(key.as_str()))
                .count()
                .await?
                > 0
            {
                invalid!(key => "Another template has this key.");
            }
            if account_mail::is_account_key(&key) {
                invalid!(key => "Keys starting with “core.” are kept for the account emails.");
            }
            check(input, &key).await?;
            let template = create!(Template {
                key: key.as_str(),
                name: input.name.trim(),
                kind: input.kind.as_str(),
            })
            .await?;
            save_version(user, &template, input).await?;
            super::record(
                user,
                "email.template_created",
                format!("Created email template “{}”", template.name),
                &template,
            )
            .await;
            template
        }
    };
    Ok(template)
}

pub async fn edit(template: Template, Query(query): Query<LocaleQuery>) -> laravel::Result<Page> {
    let locale = match super::locales().contains(&query.locale) {
        true => query.locale,
        false => i18n::locales().content_default(),
    };
    // A language without a version yet starts as a copy of the default language's.
    let mut version = match template.latest(&locale).await? {
        Some(version) => version,
        None => template.for_locale(&locale).await?.ok_or_else(|| laravel::abort(404))?,
    };
    version.locale = locale.clone();

    let mut history = Vec::new();
    for old in Version::query()
        .filter(Version::template_id.eq(template.id))
        .filter(Version::locale.eq(locale.as_str()))
        .order_by(Version::id.desc())
        .limit(50)
        .get()
        .await?
    {
        let author = match old.created_by {
            Some(id) => User::find(id).await?.map(|user| user.name),
            None => None,
        };
        history.push(EmailVersionRow {
            id: old.id,
            note: old.note,
            author,
            created_at: old.created_at,
        });
    }

    editor(Some(template), version.into(), history).await
}

async fn editor(
    template: Option<Template>,
    version: EmailDraft,
    history: Vec<EmailVersionRow>,
) -> laravel::Result<Page> {
    let variables = mjml::variables(&format!("{}{}", version.subject, version.mjml));
    Ok(inertia::render(
        "admin/email/Template",
        props! {
            template,
            version,
            history,
            variables,
            "languages" => super::locales(),
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    template: Template,
    precognition::Form(input): precognition::Form<TemplateInput>,
) -> laravel::Result<Redirect> {
    let template = save(&user, Some(template), &input).await?;
    inertia::flash("toast", "Template saved.")?;

    Ok(Redirect::to(format!(
        "/admin/email/templates/{}/edit?locale={}",
        template.id, input.locale
    )))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, template: Template) -> laravel::Result<Redirect> {
    super::record(
        &user,
        "email.template_deleted",
        format!("Deleted email template “{}”", template.name),
        &template,
    )
    .await;
    Version::query()
        .filter(Version::template_id.eq(template.id))
        .delete()
        .await?;
    template.delete().await?;
    inertia::flash("toast", "Template deleted.")?;

    Ok(redirect!(index))
}

/// Refuses MJML that doesn't compile, with the line `mrml` points at, and an account email that
/// would lose what it's for.
/// Saves `mjml` as a new marketing template called `name`, with a key made from the name, such as
/// a newsletter campaign kept to reuse. Its problems come back as errors on `name` or `mjml`.
pub async fn create_marketing(
    user: &User,
    name: &str,
    locale: &str,
    subject: &str,
    mjml: &str,
) -> laravel::Result<Template> {
    let words: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    let mut base = words.join("-");
    if !base.starts_with(|c: char| c.is_ascii_lowercase()) || base.len() < 2 {
        base = format!("campaign-{base}").trim_end_matches('-').to_owned();
    }
    base.truncate(56);
    let mut key = base.clone();
    let mut n = 2;
    while Template::on_site()
        .filter(Template::key.eq(key.as_str()))
        .count()
        .await?
        > 0
    {
        key = format!("{base}-{n}");
        n += 1;
    }
    let input: TemplateInput = serde_json::from_value(serde_json::json!({
        "key": key,
        "name": name,
        "kind": Kind::Marketing.as_str(),
        "locale": locale,
        "subject": subject,
        "mjml": mjml,
    }))?;
    input.validate().await?;
    save(user, None, &input).await
}

async fn check(input: &TemplateInput, key: &str) -> laravel::Result<()> {
    if !super::locales().contains(&input.locale) {
        invalid!(locale => "Choose one of the site's languages.");
    }
    if Kind::parse(&input.kind).is_none() {
        invalid!(kind => "Choose transactional or marketing.");
    }
    if account_mail::is_account_key(key) && input.kind != Kind::Transactional.as_str() {
        invalid!(kind => "Account emails are transactional.");
    }
    if account_mail::needs_link(key) && !mjml::variables(&input.mjml).iter().any(|name| name == "url") {
        invalid!(mjml => "Put the url placeholder back: the link is what this email is for.");
    }
    let style = style::current().await?;
    let source = mjml::apply_style(
        &mjml::with_preheader(&input.mjml, input.preheader.as_deref().unwrap_or_default()),
        &style,
    );
    if let Err(problem) = crate::compiler::compile(&source).await? {
        match problem.line {
            Some(line) => invalid!(mjml => format!("Line {line}: {}", problem.message)),
            None => invalid!(mjml => problem.message),
        }
    }
    Ok(())
}

async fn save_version(user: &User, template: &Template, input: &TemplateInput) -> laravel::Result<Version> {
    create!(Version {
        template_id: template.id,
        locale: input.locale.as_str(),
        subject: input.subject.trim(),
        preheader: input.preheader.as_deref().unwrap_or_default().trim(),
        mjml: input.mjml.as_str(),
        note: input.note.as_deref().unwrap_or_default().trim(),
        created_by: Some(user.id),
    })
    .await
}

fn is_key(key: &str) -> bool {
    (2..=64).contains(&key.len())
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
}
