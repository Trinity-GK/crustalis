use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Raw views, kept for a day or two: the visitor is a hash under a daily salt that only the
    // cache ever holds, never an address or a browser string (see `support::analytics`).
    tx.schema()
        .create("page_views", |table| {
            table.id();
            table.string("day").length(10).index();
            table.string("path").length(255);
            table.string("referrer").length(255).nullable();
            table.string("visitor").length(16);
            table.timestamp("created_at");
        })
        .await?;

    tx.schema()
        .create("page_view_totals", |table| {
            table.id();
            table.string("day").length(10);
            table.string("path").length(255);
            table.big_integer("views");
            table.big_integer("visitors");
            table.unique(["day", "path"]);
        })
        .await?;

    tx.schema()
        .create("page_view_referrers", |table| {
            table.id();
            table.string("day").length(10);
            table.string("host").length(255);
            table.big_integer("views");
            table.unique(["day", "host"]);
        })
        .await
}
