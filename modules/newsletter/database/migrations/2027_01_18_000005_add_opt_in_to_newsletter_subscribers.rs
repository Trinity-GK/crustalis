use laravel::db::AnyTransaction;

/// Part of the consent record: `double` when the address was proved by the confirmation email (or
/// the account's own confirmation), `single` when the site lets people subscribe without one.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("newsletter_subscribers", |table| {
            table.string("opt_in").length(10).default("double");
        })
        .await
}
