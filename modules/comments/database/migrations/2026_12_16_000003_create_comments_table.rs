use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table
                .foreign_id("parent_id")
                .nullable()
                .references("comments")
                .cascade_on_delete();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("name").length(80);
            table.string("email").index();
            table.text("body");
            table.string("status").length(20).default("pending").index();
            table.string("locale").length(16);
            table.timestamp("approved_at").nullable();
            table.timestamps();
            table.index(["page_id", "status"]);
        })
        .await
}
