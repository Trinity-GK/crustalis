use laravel::db::AnyTransaction;

/// Staff phone numbers and the texts each site sends (docs/features/sms.md).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // One number per account. `code` is an HMAC of the last code sent, kept until it's used, with
    // the number of wrong tries; `verified_at` is set once the code comes back.
    tx.schema()
        .create("sms_phones", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("number").length(20);
            table.timestamp("verified_at").nullable();
            table.string("code").length(64).nullable();
            table.timestamp("code_sent_at").nullable();
            table.integer("tries").default(0);
            table.timestamps();
            table.unique(["user_id"]);
        })
        .await?;

    // Each text a site sent or held back at its monthly limit, for the count and the admin's list.
    // Only the number's last digits are kept.
    tx.schema()
        .create("sms_messages", |table| {
            table.id();
            table.big_integer("site_id");
            table.big_integer("user_id").nullable().index();
            table.string("purpose").length(60);
            table.string("ending").length(8);
            table.string("status").length(10);
            table.timestamps();
            table.index(["site_id", "created_at"]);
        })
        .await?;

    Ok(())
}
