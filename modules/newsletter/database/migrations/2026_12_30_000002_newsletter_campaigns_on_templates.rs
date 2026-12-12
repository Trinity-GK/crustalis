use laravel::db::AnyTransaction;

/// Campaigns sent through the email module's templates: an audience, a time to send, pausing, the
/// tracking chosen, and the counts. Subscribers get tags.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("newsletter_campaigns", |table| {
            table.string("template_key").length(80).nullable();
            table.text("audience").default("{}");
            table.timestamp("scheduled_at").nullable();
            table.timestamp("paused_at").nullable();
            table.string("pause_reason").length(255).default("");
            table.boolean("ignore_stops").default(false);
            table.integer("run").default(0);
            table.string("tracking").length(10).default("counts");
            table.boolean("utm").default(false);
            table.integer("suppressed_count").default(0);
            table.integer("bounced_count").default(0);
            table.integer("complained_count").default(0);
            table.integer("open_count").default(0);
            table.integer("click_count").default(0);
            table.index(["status", "scheduled_at"]);
        })
        .await?;

    tx.schema()
        .create("newsletter_tags", |table| {
            table.id();
            table.big_integer("site_id").default(1);
            table.string("name").length(60);
            table.timestamps();
            table.unique(["site_id", "name"]);
        })
        .await?;

    tx.schema()
        .create("newsletter_subscriber_tags", |table| {
            table.id();
            table.big_integer("subscriber_id");
            table.big_integer("tag_id").index();
            table.timestamps();
            table.unique(["subscriber_id", "tag_id"]);
        })
        .await
}
