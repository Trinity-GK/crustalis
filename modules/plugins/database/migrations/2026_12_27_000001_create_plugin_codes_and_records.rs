use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A plugin's WebAssembly, apart from `plugins` so reloading the list never reads it.
    tx.schema()
        .create("plugin_codes", |table| {
            table.id();
            table.big_integer("plugin_id").unique();
            table.string("digest").length(64);
            table.binary("code");
            table.timestamps();
        })
        .await?;

    // What plugins keep with the `records` capability: text by collection and key, per site.
    tx.schema()
        .create("plugin_records", |table| {
            table.id();
            table.big_integer("plugin_id");
            table.big_integer("site_id");
            table.string("collection").length(64);
            table.string("key").length(200);
            table.text("value");
            table.timestamps();
            table.unique(["plugin_id", "site_id", "collection", "key"]);
        })
        .await
}
