use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("contact_messages", |table| {
            // Set when a module's form sent the message (the forms module): its name, and the
            // answers as a JSON list of `{ "label": …, "value": … }`.
            table.string("form").length(255).nullable();
            table.text("fields").nullable();
        })
        .await
}
