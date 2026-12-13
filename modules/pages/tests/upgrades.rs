//! Upgrading to 2.0: the parts of the kernel's migrations that made page tables are the pages
//! module's now, under new names, so they must do nothing where the old ones already ran.

use laravel::db::{self, col};
use laravel::testing::prelude::*;

/// What the kernel's `create_audit_logs_table`, `create_content_and_token_tables`, `add_languages`,
/// `create_sites_table` and `tags_and_audit_per_site` did for pages before 2.0.
const TAKEN_FROM_THE_KERNEL: [&str; 5] = [
    "2026_12_07_000001_trash_pages",
    "2026_12_07_000003_create_page_revisions_table",
    "2026_12_08_000000_create_page_translations_table",
    "2026_12_16_000002_pages_per_site",
    "2026_12_22_000008_tags_per_site",
];

#[laravel::test]
async fn page_21_migrations_taken_from_the_kernel_skip_what_an_older_install_has(
    app: Application,
) -> laravel::Result<()> {
    // An install from before 2.0 ran the kernel's versions and none of these.
    db::table("migrations")
        .filter(col("migration").is_in(TAKEN_FROM_THE_KERNEL))
        .delete()
        .await?;

    app.command("migrate").await.assert_successful();

    let ran: Vec<String> = db::table("migrations")
        .filter(col("migration").is_in(TAKEN_FROM_THE_KERNEL))
        .pluck("migration")
        .await?;
    assert_eq!(ran.len(), TAKEN_FROM_THE_KERNEL.len(), "ran: {ran:?}");

    Ok(())
}
