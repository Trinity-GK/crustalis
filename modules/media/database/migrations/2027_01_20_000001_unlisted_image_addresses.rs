use laravel::db::AnyTransaction;

/// Image sizes are at `/img/{directory}/…` now, the upload's own unguessable name, rather than
/// `/img/{id}/…`, which let anyone walk the ids to images nobody had published, such as a member's
/// pictures waiting for review. Images uploaded before keep answering on their old addresses too,
/// which saved pages, caches and sent emails hold.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("media", |table| {
            table.boolean("numbered_address").default(false);
            table.index(["directory"]);
        })
        .await?;
    // `TRUE`, not `1`: PostgreSQL won't put an integer in a boolean column.
    tx.query("UPDATE media SET numbered_address = TRUE").statement().await?;

    Ok(())
}
