use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("social_accounts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // `google`, `github` or `microsoft`, and the person's stable ID there.
            table.string("provider").length(32);
            table.string("provider_id");
            table.timestamps();
            table.unique(["provider", "provider_id"]);
        })
        .await
}
