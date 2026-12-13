//! `GET /admin/exports/{key}?format=csv|xlsx&…`: one list as a file, filtered by the rest of the
//! query string as the list itself filters. Needs the list's own permission, and goes in the audit
//! log, since exports are where personal data leaves the site.

use laravel::http::Download;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};

use crate::writer;
use cms_kernel::models::User;
use cms_kernel::modules::exports;
use cms_kernel::support::audit::Entry;
use cms_kernel::support::i18n;

#[derive(Serialize, Deserialize, Enum, Clone, Copy, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    Csv,
    Xlsx,
}

#[laravel::query]
pub struct Choice {
    /// Excel unless it says CSV.
    format: Option<Format>,
}

pub async fn show(
    Authenticated(user): Authenticated<User>,
    Params(key): Params<String>,
    request: Request,
) -> laravel::Result<Download> {
    let (_, export) = exports::all()
        .into_iter()
        .find(|(_, export)| export.key == key)
        .or_abort(404)?;
    laravel::abort_unless(user.can_do(export.permission).await?, 403)?;
    let format = request.query::<Choice>().await?.format.unwrap_or(Format::Xlsx);

    let table = (export.table)(&request, &user).await?;
    let label = i18n::trans(export.label);
    let columns: Vec<String> = table.columns.iter().map(|column| i18n::trans(column)).collect();
    let (bytes, extension) = match format {
        Format::Csv => (writer::csv(&columns, &table.rows), "csv"),
        Format::Xlsx => (writer::xlsx(&label, &columns, &table.rows)?, "xlsx"),
    };

    Entry::new(
        "export.downloaded",
        format!(
            "Exported {} ({} rows, {})",
            export.label,
            table.rows.len(),
            extension.to_uppercase()
        ),
    )
    .by(user.id)
    .with(serde_json::json!({ "list": export.key, "rows": table.rows.len(), "format": extension }))
    .record()
    .await;

    let name = format!(
        "{}-{}.{extension}",
        export.key.replace('.', "-"),
        laravel::now().format("%Y-%m-%d")
    );
    Ok(Download::new(name, bytes))
}
