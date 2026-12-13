use laravel::db::AnyTransaction;

/// Trashed pages. Until 2.0 the kernel's `create_audit_logs_table` added this column, so a site
/// that ran that one already has it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.schema().has_column("pages", "deleted_at").await? {
        return Ok(());
    }

    tx.schema()
        .alter("pages", |table| {
            table.timestamp("deleted_at").nullable().index();
        })
        .await
}
