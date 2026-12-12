//! `import:wordpress` and `import:markdown`: the same imports as Admin → Import, run here and now
//! instead of from the queue. See docs/importing.md.

use std::path::Path;

use laravel::console::{Console, command};

use crate::importing::{self, ImportError, Plan, Summary, markdown_files, wxr};
use cms_kernel::models::User;

/// Import pages and posts from a WordPress export (WXR .xml file).
#[command("import:wordpress")]
pub async fn wordpress(
    /// The export file, from Tools → Export in WordPress.
    file: String,
    /// Only say what would be imported.
    #[arg(long)]
    dry_run: bool,
    /// The email of the user who writes what no WordPress author's email matches.
    #[arg(long)]
    fallback_user: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let plan = std::fs::read(&file)
        .map_err(|error| ImportError::Invalid(error.to_string()))
        .and_then(|bytes| wxr::parse(&bytes));
    import(console, plan, dry_run, fallback_user).await
}

/// Import pages from Markdown files with front matter: a folder or a .zip.
#[command("import:markdown")]
pub async fn markdown(
    /// A folder of .md files, or a .zip of them.
    path: String,
    /// Only say what would be imported.
    #[arg(long)]
    dry_run: bool,
    /// The email of the user who writes what no `author` in the front matter matches.
    #[arg(long)]
    fallback_user: Option<String>,
    console: &mut Console,
) -> laravel::Result<u8> {
    let path = Path::new(&path);
    let plan = if path.is_dir() {
        markdown_files::from_folder(path)
    } else {
        std::fs::read(path)
            .map_err(|error| ImportError::Invalid(error.to_string()))
            .and_then(|bytes| markdown_files::from_zip(&bytes))
    };
    import(console, plan, dry_run, fallback_user).await
}

async fn import(
    console: &mut Console,
    plan: Result<Plan, ImportError>,
    dry_run: bool,
    fallback_user: Option<String>,
) -> laravel::Result<u8> {
    let plan = match plan {
        Ok(plan) => plan,
        Err(error) => {
            console.error(error.to_string());
            return Ok(1);
        }
    };

    let fallback = match fallback_user {
        Some(email) => match User::first_where(User::email.eq(email.trim().to_lowercase())).await? {
            Some(user) => Some(user.id),
            None => {
                console.error(format!("No user has the email {email}."));
                return Ok(1);
            }
        },
        None => None,
    };

    if dry_run {
        report(console, "Would import", &importing::summarise(&plan).await?);
        return Ok(0);
    }

    let total = plan.items.len();
    let summary = importing::apply(&plan, None, fallback, move |done| {
        Box::pin(async move {
            if done % 50 == 0 || done == total {
                tracing::info!("imported {done} of {total}");
            }
            Ok(())
        })
    })
    .await?;
    report(console, "Imported", &summary);

    Ok(0)
}

fn report(console: &mut Console, verb: &str, summary: &Summary) {
    console.line(format!(
        "{verb} {} pages and {} posts: {} new, {} updated, {} images, {} redirects.",
        summary.pages, summary.posts, summary.created, summary.updated, summary.images, summary.redirects
    ));
    for problem in &summary.problems {
        console.line(format!("  ⚠ {problem}"));
    }
}
