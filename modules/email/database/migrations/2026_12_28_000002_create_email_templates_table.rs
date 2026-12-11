use laravel::db::AnyTransaction;

/// Templates, a version per save and language, and a log of every email sent through them.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("email_templates", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.string("key").length(64);
            table.string("name");
            table.string("kind").length(20).default("transactional");
            table.timestamps();
            table.unique(["site_id", "key"]);
        })
        .await?;

    tx.schema()
        .create("email_template_versions", |table| {
            table.id();
            table.big_integer("template_id").index();
            table.string("locale").length(16);
            table.string("subject");
            table.string("preheader").default("");
            table.text("mjml");
            table.string("note").default("");
            table.big_integer("created_by").nullable();
            table.timestamps();
            table.index(["template_id", "locale"]);
        })
        .await?;

    tx.schema()
        .create("email_sends", |table| {
            table.id();
            table.big_integer("site_id").default(1).index();
            table.string("source").length(64);
            table.big_integer("template_id").nullable().index();
            table.big_integer("version_id").nullable();
            table.big_integer("user_id").nullable().index();
            table.string("address_hash").length(64).index();
            table.string("kind").length(20);
            table.string("status").length(20).default("queued");
            table.string("error").nullable();
            table.timestamp("sent_at").nullable();
            table.timestamps();
        })
        .await
}
