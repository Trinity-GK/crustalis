use laravel::db::AnyTransaction;

/// What a send belongs to (a campaign, say), the opens and clicks counted per campaign and link,
/// and, only when a site tracks per person, each open and click of a send.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("email_sends", |table| {
            table.string("reference").length(64).nullable();
            table.index(["site_id", "reference", "address_hash"]);
        })
        .await?;

    tx.schema()
        .create("email_link_counts", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.string("reference").length(64);
            table.string("kind").length(10);
            table.text("url");
            table.string("url_hash").length(64);
            table.integer("count").default(0);
            table.timestamps();
            table.unique(["site_id", "reference", "kind", "url_hash"]);
        })
        .await?;

    tx.schema()
        .create("email_events", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.big_integer("send_id").index();
            table.string("kind").length(10);
            table.text("url").nullable();
            table.timestamps();
            table.index(["site_id", "created_at"]);
        })
        .await
}
