//! The assistant's tools for email templates: listing them, trying MJML, and saving a version.
//! Sending stays with people and with the features that send, so no tool sends an email.

use laravel::validation::Validate;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::TEMPLATES;
use crate::admin::templates::{TemplateInput, save};
use crate::mjml::{self, Values};
use crate::models::{Template, Version};
use crate::{sending, style};
use cms_kernel::models::User;
use cms_kernel::tools::{Effect, Tool, ToolFuture, args};

pub const TOOLS: &[Tool] = &[
    Tool {
        name: "email_templates",
        title: "List email templates",
        description: "The site's email templates: key, name, kind (transactional or marketing), the languages they have, and the placeholders each uses, such as {{ name }}.",
        input: r#"{"type":"object","properties":{}}"#,
        effect: Effect::Read,
        permission: Some(TEMPLATES),
        run: list,
    },
    Tool {
        name: "email_template_check",
        title: "Check MJML for an email template",
        description: "Compiles MJML with the site's email style, as the template editor does, and returns the problems (by line), warnings and placeholders, and the HTML size. Saves nothing.",
        input: r#"{"type":"object","properties":{"mjml":{"type":"string","maxLength":262144}},"required":["mjml"]}"#,
        effect: Effect::Read,
        permission: Some(TEMPLATES),
        run: check,
    },
    Tool {
        name: "email_template_save",
        title: "Save an email template",
        description: "Creates an email template, or saves a new version of an existing one (by key) in one language. The MJML must compile; old versions stay and can be restored in Admin → Email.",
        input: r#"{"type":"object","properties":{"key":{"type":"string","maxLength":64},"name":{"type":"string","maxLength":120},"kind":{"type":"string","enum":["transactional","marketing"]},"locale":{"type":"string"},"subject":{"type":"string","maxLength":200},"preheader":{"type":"string","maxLength":200},"mjml":{"type":"string","maxLength":262144},"note":{"type":"string","maxLength":200}},"required":["key","name","kind","locale","subject","mjml"]}"#,
        effect: Effect::Write,
        permission: Some(TEMPLATES),
        run: store,
    },
];

fn list(_user: &User, _input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let mut templates = Vec::new();
        for template in Template::on_site().order_by(Template::key.asc()).get().await? {
            let versions = Version::query()
                .filter(Version::template_id.eq(template.id))
                .order_by(Version::id.desc())
                .get()
                .await?;
            let mut languages: Vec<&str> = versions.iter().map(|version| version.locale.as_str()).collect();
            languages.sort_unstable();
            languages.dedup();
            let variables = versions
                .first()
                .map(|version| mjml::variables(&format!("{}{}", version.subject, version.mjml)))
                .unwrap_or_default();
            templates.push(json!({
                "key": template.key,
                "name": template.name,
                "kind": template.kind,
                "languages": languages,
                "variables": variables,
                "edit_at": format!("/admin/email/templates/{}/edit", template.id),
            }));
        }
        Ok(json!({ "templates": templates }))
    })
}

#[derive(Deserialize)]
struct Check {
    mjml: String,
}

fn check(_user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let Check { mjml: source } = args(input)?;
        let styled = mjml::apply_style(&source, &style::current().await?);
        Ok(match sending::render_source(&styled, "", &Values::new()).await? {
            Ok(rendered) => json!({
                "compiles": true,
                "problems": [],
                "warnings": mjml::warnings(&source, &rendered.html),
                "variables": mjml::variables(&source),
                "html_bytes": rendered.html.len(),
            }),
            Err(problem) => {
                json!({ "compiles": false, "problems": [problem], "warnings": [], "variables": mjml::variables(&source) })
            }
        })
    })
}

fn store(user: &User, input: Value) -> ToolFuture<'_> {
    Box::pin(async move {
        let input: TemplateInput = args(input)?;
        input.validate().await?;
        let existing = Template::on_site()
            .filter(Template::key.eq(input.key.trim()))
            .first()
            .await?;
        let template = save(user, existing, &input).await?;
        Ok(json!({
            "key": template.key,
            "name": template.name,
            "kind": template.kind,
            "locale": input.locale,
            "edit_at": format!("/admin/email/templates/{}/edit?locale={}", template.id, input.locale),
        }))
    })
}
