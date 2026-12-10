use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A form editors build in the admin and put on pages with a ```` ```form ```` block.
#[model(hooks)]
#[derive(TS)]
#[ts(export)]
pub struct Form {
    pub id: u64,
    #[default]
    pub site_id: u64,
    pub name: String,
    /// Where it lives on the site: `/forms/<slug>`.
    pub slug: String,
    /// The fields, as a JSON list of [`FormField`]; read them with [`Form::questions`].
    pub fields: String,
    /// Shown to the visitor once the form is sent.
    pub success_message: String,
    /// Addresses each submission is emailed to, separated by commas; empty for none.
    pub notify: Option<String>,
    #[ts(type = "string")]
    pub created_at: Timestamp,
    #[ts(type = "string")]
    pub updated_at: Timestamp,
}

/// One question on a form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FormField {
    /// The answer's name in a submission, made from the label when the form is saved.
    #[serde(default)]
    pub key: String,
    pub label: String,
    pub kind: FieldKind,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub help: Option<String>,
    /// The choices of a `choice` field.
    #[serde(default)]
    pub options: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename = "FormFieldKind")]
pub enum FieldKind {
    Text,
    Email,
    LongText,
    Number,
    Choice,
    Checkbox,
}

impl Form {
    pub fn questions(&self) -> Vec<FormField> {
        serde_json::from_str(&self.fields).unwrap_or_default()
    }

    pub fn notify_addresses(&self) -> Vec<String> {
        addresses(self.notify.as_deref().unwrap_or_default())
    }
}

/// Email addresses in `text`, separated by commas, semicolons or whitespace.
pub fn addresses(text: &str) -> Vec<String> {
    text.split([',', ';', ' ', '\n', '\t'])
        .map(str::trim)
        .filter(|address| !address.is_empty())
        .map(str::to_lowercase)
        .collect()
}

cms_kernel::site_owned!(Form);

#[factory(Form)]
pub struct FormFactory;

impl FormFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Form> {
        create!(Form {
            name: "Quote request",
            slug: fake.unique().slug(),
            fields: r#"[{"key":"name","label":"Name","kind":"text","required":true},{"key":"email","label":"Email","kind":"email","required":true},{"key":"budget","label":"Budget","kind":"choice","required":false,"options":["Small","Large"]}]"#,
            success_message: "Thanks, we'll be in touch.",
            notify: None::<String>,
        })
    }
}
