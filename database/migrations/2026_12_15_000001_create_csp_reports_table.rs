use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("csp_reports", |table| {
            table.id();
            table.string("directive").length(60);
            table.string("blocked").length(255);
            table.string("document_path").length(255);
            table.big_integer("count").default(1);
            // created_at is when it was first seen, updated_at when it was last seen.
            table.timestamps();
            table.unique(["directive", "blocked", "document_path"]);
            table.index(["updated_at"]);
        })
        .await
}
