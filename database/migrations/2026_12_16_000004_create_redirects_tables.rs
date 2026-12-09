use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Redirects staff add by hand; renamed pages keep using `page_redirects`.
    tx.schema()
        .create("redirects", |table| {
            table.id();
            table.string("from_path").length(255).unique();
            table.string("to").length(2048);
            table.integer("status").default(301);
            table.string("note").length(500).nullable();
            table.big_integer("hits").default(0);
            table.timestamp("last_hit_at").nullable();
            table.timestamps();
        })
        .await?;

    // Public paths that answered 404, counted: no addresses, browsers or referrers.
    tx.schema()
        .create("not_found_paths", |table| {
            table.id();
            table.string("path").length(255).unique();
            table.big_integer("hits").default(1);
            // created_at is when it was first seen, updated_at when it was last seen.
            table.timestamps();
            table.index(["updated_at"]);
        })
        .await
}
