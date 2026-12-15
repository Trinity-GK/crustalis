use laravel::db::AnyTransaction;

/// Members' entries: the item itself is a `pages` row; this is whose it is and where it stands.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("submissions", |table| {
            table.id();
            table.big_integer("site_id");
            table.foreign_id("page_id").references("pages").cascade_on_delete();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("content_type").length(64);
            table.string("state").length(16);
            table.text("reason").nullable();
            table.timestamp("sent_at").nullable();
            table.timestamp("decided_at").nullable();
            table.big_integer("decided_by").nullable();
            table.timestamps();
            table.unique(["page_id"]);
            table.index(["site_id", "state"]);
            table.index(["user_id"]);
        })
        .await
}
