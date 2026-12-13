//! The editor's preview: the markup as typed, saved or not, filled with the template's sample data
//! and drawn as pictures of its first pages. (The admin can't show a PDF inside itself: its pages
//! may not be framed.)

use base64::Engine;
use laravel::prelude::*;
use serde::Serialize;
use ts_rs::TS;

use crate::templates;

#[laravel::input]
#[validate(authenticated)]
pub struct PreviewInput {
    #[validate(required, max_length(64))]
    template: String,
    #[validate(max_length(200000))]
    source: Option<String>,
}

#[derive(Serialize, TS)]
#[ts(export, rename = "PdfPreview")]
pub struct Preview {
    /// The pages as `data:` addresses of PNG pictures.
    pages: Vec<String>,
    problem: Option<String>,
}

pub async fn store(Valid(input): Valid<PreviewInput>) -> laravel::Result<Json<Preview>> {
    let starter = super::starter(&input.template)?;
    let markdown = Some(starter.sample_markdown).filter(|markdown| !markdown.is_empty());
    let source = input.source.unwrap_or_default();

    Ok(Json(
        match templates::pictures(source, &(starter.sample)(), markdown).await? {
            Ok(pictures) => Preview {
                pages: pictures
                    .iter()
                    .map(|png| {
                        format!(
                            "data:image/png;base64,{}",
                            base64::engine::general_purpose::STANDARD.encode(png)
                        )
                    })
                    .collect(),
                problem: None,
            },
            Err(problem) => Preview {
                pages: Vec::new(),
                problem: Some(problem),
            },
        },
    ))
}
