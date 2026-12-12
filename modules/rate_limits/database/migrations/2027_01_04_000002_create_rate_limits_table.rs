use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Limits staff set on the site's addresses, on top of the ones the code sets.
    tx.schema()
        .create("rate_limits", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            // `/contact`, `/blog/*` (the address and everything under it) or `/*` (the whole site).
            table.string("path").length(255);
            // `any`, `get` (reading) or `post` (sending forms and other changes).
            table.string("method").length(10).default("any");
            table.integer("max_requests");
            // `minute`, `hour` or `day`.
            table.string("per").length(10).default("minute");
            table.string("note").length(500).nullable();
            table.timestamps();
            table.unique(["site_id", "path", "method"]);
        })
        .await
}
