use laravel::db::AnyTransaction;

/// "Was this helpful?" answers and poll votes (docs/features/feedback.md). `voter` is `user:<id>`
/// for an account, else the visitor's hash for the day (`support::fingerprint::visitor`), so the
/// unique indexes allow one answer and one vote per poll a day, or ever for an account.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feedback_answers", |table| {
            table.id();
            table.big_integer("site_id");
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.boolean("helpful");
            table.text("comment").nullable();
            table.string("locale").length(20);
            table.string("voter").length(64);
            table.big_integer("user_id").nullable().index();
            table.timestamps();
            table.unique(["page_id", "voter"]);
        })
        .await?;

    tx.schema()
        .create("feedback_votes", |table| {
            table.id();
            table.big_integer("site_id");
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.string("poll").length(60);
            // The chosen choices' positions, as a JSON list such as `[0, 2]`.
            table.string("choices").length(100);
            table.string("voter").length(64);
            table.big_integer("user_id").nullable().index();
            table.timestamps();
            table.unique(["page_id", "poll", "voter"]);
        })
        .await?;

    Ok(())
}
