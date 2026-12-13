use laravel::db::AnyTransaction;

/// Pages' short codes (docs/features/qr-codes.md). A code is unique across sites, since `/q/{code}`
/// doesn't name one.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("qr_codes", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("code").length(16).unique();
            table.big_integer("page_id").index();
            table.string("locale").length(10).default("");
            table.string("campaign").length(100).default("");
            table.big_integer("created_by").nullable();
            table.timestamps();
        })
        .await?;

    Ok(())
}
