use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("third_party_scripts", |table| {
            table.id();
            table.string("name").length(100);
            table.string("url").length(2048);
            // `analytics` or `marketing`: what visitors agree to before it loads.
            table.string("category").length(20);
            // Space-separated https origins the script sends data to, besides its own.
            table.string("connect_origins").length(1000).default("");
            table.boolean("active").default(true);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("consent_records", |table| {
            table.id();
            // A random ID kept in the visitor's consent cookie; nothing else identifies them.
            table.string("visitor").length(36).index();
            table.boolean("analytics");
            table.boolean("marketing");
            table.string("version").length(16);
            table.timestamps();
        })
        .await
}
