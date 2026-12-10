use laravel::db::AnyTransaction;

/// A person's role on one site, where it differs from their role everywhere else
/// (`users.role`). Admins are admins on every site, so they never need one.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("site_roles", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(64);
            table.timestamps();
            table.unique(["site_id", "user_id"]);
        })
        .await?;

    Ok(())
}
