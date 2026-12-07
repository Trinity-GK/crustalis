use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("menu_items", |table| {
            table.id();
            // Which menu: `main` (the header) or `footer`.
            table.string("menu").length(16);
            table.integer("position").default(0);
            table.string("label").length(80);
            // Labels in other languages, as a JSON object like {"ja": "会社概要"}.
            table.text("labels").nullable();
            // A link to a CMS page follows its renames and translations; otherwise `url`.
            table.foreign_id("page_id").nullable().references("pages").null_on_delete();
            table.string("url").length(2000).nullable();
            table.boolean("new_tab").default(false);
            table.timestamps();
            table.index(["menu", "position"]);
        })
        .await
}
