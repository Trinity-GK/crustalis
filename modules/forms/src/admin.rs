//! Forms under Admin → Forms, for staff with `forms.manage` (the route group checks it).

use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::InvalidInput;
use serde_json::json;

use crate::models::{FieldKind, Form, FormField, addresses};
use cms_kernel::http::precognition;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

const MAX_FIELDS: usize = 30;
const MAX_OPTIONS: usize = 30;
const MAX_NOTIFY: usize = 10;

#[laravel::input]
#[validate(authenticated)]
pub struct FormInput {
    #[validate(required, max_length(120))]
    name: String,
    #[transform(lowercase)]
    #[validate(bail, required, max_length(120), regex(r"\A[a-z0-9]+(?:-[a-z0-9]+)*\z").message("The slug may only contain lowercase letters, numbers and single dashes."))]
    slug: String,
    /// The form's fields, each a [`FormField`]; checked by `accept`.
    #[serde(default)]
    fields: Vec<serde_json::Value>,
    #[validate(required, max_length(1000))]
    success_message: String,
    #[serde(default)]
    #[validate(max_length(1000))]
    notify: Option<String>,
}

/// What the form will store, once every field and address checks out.
struct Accepted {
    fields: String,
    notify: Option<String>,
}

pub async fn index() -> laravel::Result<Page> {
    let forms = Form::on_site()
        .order_by(Form::name.asc())
        .paginate(20)
        .await?
        .with_query_string();

    Ok(inertia::render("admin/forms/Index", props! { forms }))
}

pub async fn create() -> Page {
    inertia::render(
        "admin/forms/Form",
        props! { "form" => None::<Form>, "fields" => Vec::<FormField>::new() },
    )
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    precognition::Form(input): precognition::Form<FormInput>,
) -> laravel::Result<Redirect> {
    let accepted = accept(&input, None).await?;
    let form = create!(Form {
        name: input.name.trim(),
        slug: &input.slug,
        fields: accepted.fields,
        success_message: input.success_message.trim(),
        notify: accepted.notify,
    })
    .await?;

    record(&user, "form.created", format!("Created form “{}”", form.name), &form).await;
    inertia::flash("toast", "Form created.")?;

    Ok(redirect!(index))
}

pub async fn edit(form: Form) -> Page {
    let fields = form.questions();
    inertia::render("admin/forms/Form", props! { "form" => Some(form), fields })
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut form: Form,
    precognition::Form(input): precognition::Form<FormInput>,
) -> laravel::Result<Redirect> {
    let accepted = accept(&input, Some(form.id)).await?;
    update!(form {
        name: input.name.trim(),
        slug: &input.slug,
        fields: accepted.fields,
        success_message: input.success_message.trim(),
        notify: accepted.notify,
    })
    .await?;

    record(&user, "form.updated", format!("Saved form “{}”", form.name), &form).await;
    inertia::flash("toast", "Form saved.")?;

    Ok(redirect!(edit, &form))
}

pub async fn destroy(Authenticated(user): Authenticated<User>, form: Form) -> laravel::Result<Redirect> {
    record(&user, "form.deleted", format!("Deleted form “{}”", form.name), &form).await;
    form.delete().await?;
    inertia::flash("toast", "Form deleted.")?;

    Ok(redirect!(index))
}

async fn record(user: &User, event: &'static str, description: String, form: &Form) {
    Entry::new(event, description)
        .by(user.id)
        .on("form", form.id)
        .with(json!({ "slug": form.slug }))
        .record()
        .await;
}

/// Checks the fields and addresses (the input rules can't see inside them), and gives each field
/// a key made from its label, unique on the form. `editing` is the form being saved, if it exists.
async fn accept(input: &FormInput, editing: Option<u64>) -> laravel::Result<Accepted> {
    let mut errors = InvalidInput::new();

    let mut taken = Form::on_site().filter(Form::slug.eq(input.slug.as_str()));
    if let Some(id) = editing {
        taken = taken.filter(Form::id.ne(id));
    }
    if taken.count().await? > 0 {
        errors.add("slug", "Another form already uses this slug.");
    }
    let mut fields: Vec<FormField> = Vec::with_capacity(input.fields.len());

    if input.fields.is_empty() {
        errors.add("fields", "Add at least one field.");
    }
    if input.fields.len() > MAX_FIELDS {
        errors.add("fields", "A form can have up to 30 fields.");
    }

    for (index, field) in input.fields.iter().take(MAX_FIELDS).enumerate() {
        let mut field = field.clone();
        // A new field's empty key and label arrive as nulls too; the key is made from the label below.
        for text in ["key", "label"] {
            if field.get(text).is_some_and(serde_json::Value::is_null) {
                field[text] = "".into();
            }
        }
        // Blank lines arrive as nulls (empty strings are read as missing).
        if let Some(options) = field.get_mut("options").and_then(serde_json::Value::as_array_mut) {
            options.retain(serde_json::Value::is_string);
        }
        let Ok(field) = serde_json::from_value::<FormField>(field) else {
            errors.add(format!("fields.{index}.kind"), "Choose what kind of field this is.");
            continue;
        };
        let label = field.label.trim();
        if label.is_empty() || label.chars().count() > 120 {
            errors.add(
                format!("fields.{index}.label"),
                "Give the field a label of up to 120 characters.",
            );
        }
        let help = field.help.as_deref().map(str::trim).filter(|help| !help.is_empty());
        if help.is_some_and(|help| help.chars().count() > 255) {
            errors.add(format!("fields.{index}.help"), "Keep the help to 255 characters.");
        }
        let options: Vec<String> = match field.kind {
            FieldKind::Choice => field
                .options
                .iter()
                .map(|option| option.trim().to_owned())
                .filter(|option| !option.is_empty())
                .collect(),
            _ => Vec::new(),
        };
        if field.kind == FieldKind::Choice
            && (options.is_empty()
                || options.len() > MAX_OPTIONS
                || options.iter().any(|option| option.chars().count() > 120))
        {
            errors.add(
                format!("fields.{index}.options"),
                "A choice needs 1 to 30 options of up to 120 characters.",
            );
        }

        let key = unique_key(&key_for(label, index), &fields);
        fields.push(FormField {
            key,
            label: label.to_owned(),
            kind: field.kind,
            required: field.required,
            help: help.map(str::to_owned),
            options,
        });
    }

    let notify = addresses(input.notify.as_deref().unwrap_or_default());
    if notify.len() > MAX_NOTIFY || notify.iter().any(|address| !is_email(address)) {
        errors.add("notify", "Enter up to 10 email addresses, separated by commas.");
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    Ok(Accepted {
        fields: serde_json::to_string(&fields)?,
        notify: (!notify.is_empty()).then(|| notify.join(", ")),
    })
}

/// `Your e-mail` → `your_e_mail`; a label with no letters or digits gets `field_<n>`.
fn key_for(label: &str, index: usize) -> String {
    let key: String = label
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_")
        .chars()
        .take(40)
        .collect();
    match key.is_empty() {
        true => format!("field_{}", index + 1),
        false => key,
    }
}

fn unique_key(key: &str, taken: &[FormField]) -> String {
    let mut candidate = key.to_owned();
    let mut n = 2;
    while taken.iter().any(|field| field.key == candidate) {
        candidate = format!("{key}_{n}");
        n += 1;
    }
    candidate
}

/// Good enough to catch typos; the mailer has the final say.
pub fn is_email(address: &str) -> bool {
    let Some((local, domain)) = address.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !address.contains(char::is_whitespace)
        && !domain.contains('@')
        && address.len() <= 255
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forms_keys_come_from_labels() {
        assert_eq!(key_for("Your e-mail", 0), "your_e_mail");
        assert_eq!(key_for("お名前", 2), "field_3");
        assert!(is_email("a@b.co"));
        assert!(!is_email("a@b"));
        assert!(!is_email("a b@c.de"));
    }
}
