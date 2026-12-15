use laravel::db::AnyTransaction;

/// Members' public profiles, one per member per site (docs/features/profiles.md).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("profiles", |table| {
            table.id();
            table.big_integer("site_id");
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("handle").length(30);
            table.string("display_name").length(60);
            table.text("bio").default("");
            table.text("links").default("[]");
            table.string("avatar_disk").length(64).nullable();
            table.string("avatar_path").length(255).nullable();
            table.boolean("public").default(false);
            table.boolean("searchable").default(false);
            table.timestamp("hidden_at").nullable();
            table.big_integer("hidden_by").nullable();
            table.timestamps();
            table.unique(["site_id", "handle"]);
            table.unique(["site_id", "user_id"]);
        })
        .await
}
