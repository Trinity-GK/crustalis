//! The editor's live preview: MJML as typed, saved or not, compiled with the site's style and the
//! sample values the editor filled in. The admin draws the HTML in a sandboxed frame.

use std::collections::BTreeMap;

use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::mjml::{self, Problem, Values};
use crate::{sending, style};

#[laravel::input]
#[validate(authenticated)]
pub struct PreviewInput {
    #[validate(max_length(262144))]
    mjml: Option<String>,
    #[validate(max_length(200))]
    subject: Option<String>,
    #[validate(max_length(200))]
    preheader: Option<String>,
    /// Sample values by placeholder name.
    #[serde(default)]
    values: BTreeMap<String, String>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "EmailPreview")]
pub struct Preview {
    subject: String,
    html: String,
    problems: Vec<Problem>,
    warnings: Vec<Problem>,
    variables: Vec<String>,
}

pub async fn store(Valid(input): Valid<PreviewInput>) -> laravel::Result<Json<Preview>> {
    let style = style::current().await?;
    let (mjml_source, subject) = (input.mjml.unwrap_or_default(), input.subject.unwrap_or_default());
    let source = mjml::apply_style(
        &mjml::with_preheader(&mjml_source, input.preheader.as_deref().unwrap_or_default()),
        &style,
    );
    let variables = mjml::variables(&format!("{subject}{mjml_source}"));
    let subject = mjml::apply_style(&subject, &style);

    let mut values = Values::new()
        .text("unsubscribe_url", "#")
        .text("unsubscribe_label", "Unsubscribe");
    for name in &variables {
        let sample = input.values.get(name).filter(|value| !value.is_empty());
        values = match (name.as_str(), sample) {
            (_, Some(value)) => values.text(name.as_str(), value.as_str()),
            ("unsubscribe_url" | "unsubscribe_label", None) => values,
            (_, None) => values.text(name.as_str(), format!("[{name}]")),
        };
    }

    Ok(Json(match sending::render_source(&source, &subject, &values).await? {
        Ok(rendered) => Preview {
            subject: rendered.subject,
            warnings: mjml::warnings(&mjml_source, &rendered.html),
            html: rendered.html,
            problems: Vec::new(),
            variables,
        },
        Err(problem) => Preview {
            subject,
            html: String::new(),
            problems: vec![problem],
            warnings: Vec::new(),
            variables,
        },
    }))
}
