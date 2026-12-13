use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // One person on one date of an event: `going` while there's room, else `waiting` in the order
    // they signed up. `token` is their link to cancel; `reminded_at` is set once the day-before
    // reminder is sent.
    tx.schema()
        .create("event_signups", |table| {
            table.id();
            table.big_integer("site_id");
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.timestamp("starts_at");
            table.string("name").length(120);
            table.string("email").length(255);
            table.string("locale").length(10).default("en");
            table.string("status").length(10).default("going");
            table.string("token").length(64);
            table.timestamp("reminded_at").nullable();
            table.timestamps();
            table.unique(["page_id", "starts_at", "email"]);
            table.unique(["token"]);
            table.index(["site_id", "starts_at"]);
        })
        .await
}
