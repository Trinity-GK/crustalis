use laravel::db::AnyTransaction;

/// Things people book and their bookings (docs/features/bookings.md).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // `hours` is an opening-hours value (the pages module's field), whose dates without times are
    // closed days. Slots start every `length_minutes + gap_minutes` from each opening.
    tx.schema()
        .create("booking_services", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("name").length(120);
            table.string("slug").length(80);
            table.text("description").default("");
            table.integer("length_minutes");
            table.integer("gap_minutes").default(0);
            table.text("hours");
            table.string("time_zone").length(64).default("UTC");
            table.integer("days_ahead").default(30);
            table.integer("notice_minutes").default(60);
            table.boolean("needs_confirmation").default(false);
            table.boolean("active").default(true);
            table.timestamps();
            table.unique(["site_id", "slug"]);
        })
        .await?;

    // `held_from` is `starts_at` while the booking holds its time and empty once it's cancelled, so
    // the unique index lets one booking hold a time, however many press at once.
    tx.schema()
        .create("bookings", |table| {
            table.id();
            table.big_integer("site_id");
            table.foreign_id("service_id").references("booking_services").cascade_on_delete();
            table.timestamp("starts_at");
            table.timestamp("ends_at");
            table.timestamp("held_from").nullable();
            table.string("name").length(120);
            table.string("email").length(255);
            table.big_integer("user_id").nullable().index();
            table.string("locale").length(10).default("en");
            table.string("status").length(12).default("confirmed");
            table.string("token").length(64).unique();
            table.integer("sequence").default(0);
            table.text("notes").default("");
            table.timestamp("reminded_at").nullable();
            table.big_integer("created_by").nullable();
            table.timestamps();
            table.unique(["service_id", "held_from"]);
            table.index(["site_id", "starts_at"]);
            table.index(["email"]);
        })
        .await?;

    Ok(())
}
