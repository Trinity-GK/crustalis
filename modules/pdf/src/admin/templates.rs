use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use ts_rs::TS;

use crate::templates::{self, Template, Version};
use cms_kernel::models::User;

/// `/admin/pdf`: the templates.
pub async fn index() -> laravel::Result<Page> {
    let templates = templates::rows().await?;
    Ok(inertia::render("admin/pdf/Index", props! { templates }))
}

/// A save in the editor's history.
#[derive(Serialize, TS)]
#[ts(export, rename = "PdfVersionRow")]
#[serde(rename_all = "camelCase")]
pub struct VersionRow {
    id: u64,
    note: String,
    by: Option<String>,
    #[ts(type = "string")]
    created_at: laravel::time::Timestamp,
}

pub async fn edit(Params(key): Params<String>) -> laravel::Result<Page> {
    let starter = super::starter(&key)?;
    let (source, _) = templates::current(starter).await?;
    let versions = match Template::of(starter.key).await? {
        Some(template) => templates::history(&template).await?,
        None => Vec::new(),
    };
    let authors: Vec<u64> = versions.iter().filter_map(|version| version.created_by).collect();
    let users = match authors.is_empty() {
        true => Vec::new(),
        false => User::query().filter(User::id.is_in(authors)).get().await?,
    };
    let versions: Vec<VersionRow> = versions
        .into_iter()
        .map(|version| VersionRow {
            id: version.id,
            by: version
                .created_by
                .and_then(|id| users.iter().find(|user| user.id == id))
                .map(|user| user.name.clone()),
            note: version.note,
            created_at: version.created_at,
        })
        .collect();

    Ok(inertia::render(
        "admin/pdf/Edit",
        props! {
            "template" => templates::rows().await?.into_iter().find(|row| row.key == starter.key),
            "source" => source,
            "starterSource" => starter.source,
            "versions" => versions,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct TemplateInput {
    #[validate(required, max_length(200000))]
    source: String,
    #[validate(max_length(255))]
    note: Option<String>,
}

/// Saves the markup as the newest version, once it typesets with the sample data.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    Params(key): Params<String>,
    Valid(input): Valid<TemplateInput>,
) -> laravel::Result<Redirect> {
    let starter = super::starter(&key)?;
    let markdown = Some(starter.sample_markdown).filter(|markdown| !markdown.is_empty());
    if let Err(problem) = templates::typeset(input.source.clone(), &(starter.sample)(), markdown).await? {
        invalid!(source => problem);
    }

    let template = super::saved(starter).await?;
    create!(Version {
        template_id: template.id,
        source: input.source.as_str(),
        note: input.note.as_deref().unwrap_or_default().trim(),
        created_by: Some(user.id),
    })
    .await?;
    super::record(
        &user,
        "pdf.template_saved",
        format!("Changed the PDF template “{}”", starter.name),
        &template,
    )
    .await;
    inertia::flash("toast", "Template saved.")?;

    Ok(Redirect::to(format!("/admin/pdf/templates/{}/edit", starter.key)))
}
