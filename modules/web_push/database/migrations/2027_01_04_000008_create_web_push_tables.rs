use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // One browser's subscription with a push service. `audience` is `notices` for a staff member's
    // own notices (with `user_id`) or `posts` for a visitor who wants new posts on `site_id`, all
    // of them (`tags` empty) or those with one of `tags` (tag ids, JSON). The push service's
    // address is the subscription itself, so it's kept once (`endpoint_hash`).
    tx.schema()
        .create("web_push_subscriptions", |table| {
            table.id();
            table.big_integer("site_id");
            table.big_integer("user_id").nullable();
            table.string("audience").length(10);
            table.text("endpoint");
            table.string("endpoint_hash").length(64);
            table.string("p256dh").length(100);
            table.string("auth").length(40);
            table.text("tags").nullable();
            table.timestamp("last_sent_at").nullable();
            table.timestamps();
            table.unique(["endpoint_hash", "audience"]);
            table.index(["site_id", "audience"]);
            table.index(["user_id"]);
        })
        .await?;

    // Posts already announced, so publishing one again doesn't push it twice.
    tx.schema()
        .create("web_push_announcements", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.integer("sent").default(0);
            table.timestamps();
            table.unique(["page_id"]);
        })
        .await
}
