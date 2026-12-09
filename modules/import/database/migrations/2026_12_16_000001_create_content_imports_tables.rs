use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("content_imports", |table| {
            table.id();
            table.foreign_id("user_id").nullable().references("users").null_on_delete();
            // `wordpress` or `markdown`.
            table.string("kind").length(20);
            table.string("file_name").length(255);
            // Where the uploaded file waits on the local disk until the import has run.
            table.string("path").length(255);
            table.foreign_id("fallback_author_id").nullable().references("users").null_on_delete();
            // pending (summarised, waiting to run), queued, running, finished, failed.
            table.string("status").length(20);
            table.integer("total").default(0);
            table.integer("processed").default(0);
            table.text("summary").nullable();
            table.text("error").nullable();
            table.timestamps();
        })
        .await?;

    // What each imported item became, so running the same import again updates instead of duplicating.
    tx.schema()
        .create("content_import_links", |table| {
            table.id();
            // `page` or `media`.
            table.string("kind").length(10);
            // The site the item came from, such as `wordpress:https://old.example.com` or `markdown`.
            table.string("source").length(255);
            table.string("external_id").length(255);
            table.big_integer("target_id");
            table.timestamps();
            table.unique(["kind", "source", "external_id"]);
        })
        .await?;

    // Old addresses (`/?p=12`, `/2020/01/hello-world/`) that now live elsewhere on this site.
    tx.schema()
        .create("content_import_redirects", |table| {
            table.id();
            table.string("path").length(255).unique();
            table.foreign_id("page_id").references("pages").cascade_on_delete();
            table.timestamps();
        })
        .await
}
