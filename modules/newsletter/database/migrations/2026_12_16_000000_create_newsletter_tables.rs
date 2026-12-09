use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("newsletter_subscribers", |table| {
            table.id();
            table.string("email").unique();
            table.string("locale").length(16);
            table.string("status").length(20).default("pending").index();
            table.string("token").length(64).unique();
            table.string("source").length(255);
            table.timestamp("consented_at");
            table.timestamp("confirmed_at").nullable();
            table.timestamp("unsubscribed_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("newsletter_campaigns", |table| {
            table.id();
            table.string("subject");
            table.text("body");
            table.string("locale").length(16).nullable();
            table.string("status").length(20).default("draft");
            table.integer("recipients").default(0);
            table.integer("sent_count").default(0);
            table.integer("failed_count").default(0);
            table.integer("unsubscribed_count").default(0);
            table.big_integer("last_subscriber_id").default(0);
            table.timestamp("started_at").nullable();
            table.timestamp("finished_at").nullable();
            table.timestamps();
        })
        .await
}
