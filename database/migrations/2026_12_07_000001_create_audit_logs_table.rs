use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.string("event").length(64).index();
            table.string("description").length(500);
            table.string("subject_type").length(32).nullable();
            table.big_integer("subject_id").nullable();
            table.json("properties").nullable();
            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(500).nullable();
            table.timestamp("created_at").index();
            table.index(["subject_type", "subject_id"]);
        })
        .await?;

    tx.schema()
        .alter("pages", |table| {
            table.timestamp("deleted_at").nullable().index();
        })
        .await
}
