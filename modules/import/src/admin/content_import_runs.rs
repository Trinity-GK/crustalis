//! Starting an import that was summarised (`content_imports::store`): it runs from the queue.

use laravel::inertia;
use laravel::model::update;
use laravel::prelude::*;

use crate::admin::content_imports::{self, authorize};
use crate::importing::RunImport;
use crate::models::ContentImport;
use cms_kernel::models::User;
use cms_kernel::support::audit::Entry;

pub async fn store(
    Authenticated(user): Authenticated<User>,
    content_import: ContentImport,
) -> laravel::Result<Redirect> {
    authorize(&user).await?;

    let mut import = content_import;
    if import.status != "pending" {
        inertia::flash("toast", "That import has already run.")?;
        return Ok(redirect!(content_imports::show, &import));
    }
    update!(import { status: "queued" }).await?;
    RunImport { import: import.clone() }.dispatch().await?;

    Entry::new("import.started", format!("Started importing {}", import.file_name))
        .by(user.id)
        .on("import", import.id)
        .record()
        .await;

    inertia::flash("toast", "Import started.")?;

    Ok(redirect!(content_imports::show, &import))
}
