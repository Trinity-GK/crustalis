use laravel::db::AnyTransaction;

/// Backup email providers: `mail_settings` holds the main provider (position 0) and the backups
/// tried after it, in order, when it can't send.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("mail_settings", |table| {
            table.integer("position").default(0);
        })
        .await
}
