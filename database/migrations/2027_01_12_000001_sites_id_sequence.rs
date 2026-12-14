use laravel::db::{AnyTransaction, Driver};

/// The default site was inserted with id 1, which on PostgreSQL leaves the id sequence where it was:
/// the first site an admin then created got id 1 too and failed. The sequence moves past the
/// highest id. SQLite takes the next id from the table itself, so it needs nothing.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if tx.driver() == Driver::Postgres {
        tx.query("SELECT setval(pg_get_serial_sequence('sites', 'id'), (SELECT MAX(id) FROM sites))")
            .statement()
            .await?;
    }
    Ok(())
}
