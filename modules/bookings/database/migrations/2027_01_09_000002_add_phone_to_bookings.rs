use laravel::db::AnyTransaction;

/// A number for a reminder by text, when the site sends texts (the sms module).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("bookings", |table| {
            table.string("phone").length(20).nullable();
        })
        .await
}
