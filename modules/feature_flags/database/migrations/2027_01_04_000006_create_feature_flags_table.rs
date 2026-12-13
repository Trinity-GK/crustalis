use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // A flag is off, on, or on for some: the roles listed and a share of visitors.
    tx.schema()
        .create("feature_flags", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("key").length(64);
            table.string("description").length(255).default("");
            table.string("state").length(10).default("off");
            table.string("roles").length(255).default("");
            table.integer("percent").default(0);
            table.timestamps();
            table.unique(["site_id", "key"]);
        })
        .await?;

    // An A/B test of the versions in an `experiment` block. `versions` is how many the block has,
    // learned when it's first seen; `winner` is the version kept when it ended.
    tx.schema()
        .create("experiments", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("key").length(64);
            table.string("name").length(255);
            table.string("goal").length(255);
            table.integer("versions").default(0);
            table.integer("winner").nullable();
            table.timestamp("ended_at").nullable();
            table.timestamps();
            table.unique(["site_id", "key"]);
        })
        .await?;

    // Counts only: how many visitors saw each version and how many of them reached the goal.
    tx.schema()
        .create("experiment_results", |table| {
            table.id();
            table.foreign_id("experiment_id").constrained().cascade_on_delete();
            table.integer("version");
            table.big_integer("visitors").default(0);
            table.big_integer("conversions").default(0);
            table.unique(["experiment_id", "version"]);
        })
        .await
}
