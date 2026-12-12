//! Admin → Import: upload a WordPress export or a zip of Markdown files, read what it would do
//! (the dry run), then run it from the queue (`content_import_runs`). See docs/importing.md.

use laravel::http::UploadedFile;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::storage;
use laravel::validation::invalid;
use serde_json::json;

use crate::importing::{self, DISK};
use crate::models::ContentImport;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

/// Uploads stay under the framework's 16 MB form limit; larger exports go through the console.
pub const MAX_UPLOAD_MEGABYTES: u64 = 15;

#[laravel::input]
#[validate(authenticated)]
pub struct NewImport {
    #[validate(required, max_kilobytes(15360))]
    file: UploadedFile,
    fallback_author_id: Option<u64>,
}

pub async fn index(user: Authenticated<User>) -> laravel::Result<Page> {
    authorize(&user).await?;

    let imports = ContentImport::on_site()
        .order_by(ContentImport::id.desc())
        .limit(20)
        .get()
        .await?;
    // Only an admin's import is credited to other people (`importing::apply`).
    let authors: Vec<_> = match user.is_admin() {
        true => User::query().order_by(User::name.asc()).limit(200).get().await?,
        false => Vec::new(),
    }
    .into_iter()
    .map(|author| json!({ "id": author.id, "name": author.name, "email": author.email }))
    .collect();

    Ok(inertia::render(
        "admin/imports/Index",
        props! { imports, authors, "maxMegabytes" => MAX_UPLOAD_MEGABYTES },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(input): Valid<NewImport>,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;

    let file_name: String = input.file.client_name().chars().take(255).collect();
    let kind = match file_name.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
        Some("xml") => "wordpress",
        Some("zip") => "markdown",
        _ => invalid!(file => "Upload a WordPress export (.xml) or a zip of Markdown files (.zip)."),
    };
    if let Some(author) = input.fallback_author_id
        && User::find(author).await?.is_none()
    {
        invalid!(fallback_author_id => "Choose a user from the list.");
    }

    let bytes = input.file.bytes().await?.to_vec();
    let plan = match importing::read(kind, &bytes) {
        Ok(plan) => plan,
        Err(error) => invalid!(file => error.to_string()),
    };
    let summary = importing::summarise(&plan).await?;

    let path = format!(
        "imports/{}.{}",
        laravel::str::Ulid::new().to_string().to_lowercase(),
        if kind == "wordpress" { "xml" } else { "zip" }
    );
    storage::disk(DISK)?.put(&path, bytes.as_slice()).await?;

    let import = create!(ContentImport {
        user_id: user.id,
        kind,
        file_name: &file_name,
        path: &path,
        fallback_author_id: input.fallback_author_id,
        status: "pending",
        total: i32::try_from(plan.items.len()).unwrap_or(i32::MAX),
        summary: Some(serde_json::to_string(&summary)?),
    })
    .await?;

    Entry::new("import.uploaded", format!("Uploaded {file_name} to import"))
        .by(user.id)
        .on("import", import.id)
        .record()
        .await;

    Ok(redirect!(show, &import))
}

pub async fn show(user: Authenticated<User>, content_import: ContentImport) -> laravel::Result<Page> {
    authorize(&user).await?;

    Ok(inertia::render(
        "admin/imports/Show",
        props! { "import" => content_import },
    ))
}

pub async fn authorize(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(user.can_do(crate::IMPORT).await?, 403)
}
