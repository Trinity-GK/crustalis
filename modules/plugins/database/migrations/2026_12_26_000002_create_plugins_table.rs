use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Installed plugin packages, for every site: the manifest and its files, as checked at upload.
    tx.schema()
        .create("plugins", |table| {
            table.id();
            table.string("key").length(40).unique();
            table.string("name").length(80);
            table.string("version").length(40);
            table.text("manifest");
            table.text("files");
            table.string("digest").length(64);
            table.string("signed_by").length(64).nullable();
            table.timestamps();
        })
        .await?;

    // Where each plugin is switched on, and its settings there.
    tx.schema()
        .create("plugin_sites", |table| {
            table.id();
            table.big_integer("plugin_id");
            table.big_integer("site_id");
            table.boolean("enabled").default(false);
            table.text("settings").nullable();
            table.timestamps();
            table.unique(["plugin_id", "site_id"]);
        })
        .await
}
