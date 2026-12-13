//! The saved template with its sample data, as a PDF, opened in its own tab.

use laravel::prelude::*;

use crate::templates;

pub async fn show(Params(key): Params<String>) -> laravel::Result<Response> {
    let starter = super::starter(&key)?;
    let (source, _) = templates::current(starter).await?;
    let markdown = Some(starter.sample_markdown).filter(|markdown| !markdown.is_empty());
    let pdf = templates::typeset(source, &(starter.sample)(), markdown)
        .await?
        .map_err(laravel::Error::msg)?;

    Ok(pdf
        .into_response()
        .with_header("content-type", "application/pdf")
        .with_header(
            "content-disposition",
            format!("inline; filename=\"{}-sample.pdf\"", starter.key),
        )
        .with_header("cache-control", "no-store"))
}
