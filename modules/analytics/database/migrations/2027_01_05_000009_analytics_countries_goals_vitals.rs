use laravel::db::{self, AnyTransaction};

/// Countries, campaigns, goals and Web Vitals (docs/features/analytics.md). Raw rows hold a
/// country code, never the address it came from, and roll up into daily totals like page views.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("page_views", |table| {
            table.string("country").length(2).nullable();
            table.string("utm_source").length(100).nullable();
            table.string("utm_medium").length(100).nullable();
            table.string("utm_campaign").length(100).nullable();
        })
        .await?;

    // Visitors per day for the whole site: adding up each page's visitors counted someone who
    // read two pages twice. Days rolled up before are as they were.
    tx.schema()
        .create("page_view_days", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("day").length(10);
            table.big_integer("views");
            table.big_integer("visitors");
            table.unique(["site_id", "day"]);
        })
        .await?;
    db::table("page_view_days")
        .insert_using(
            ["site_id", "day", "views", "visitors"],
            db::table("page_view_totals")
                .select((
                    "site_id",
                    "day",
                    db::col("views").sum().alias("views"),
                    db::col("visitors").sum().alias("visitors"),
                ))
                .group_by(["site_id", "day"]),
        )
        .await?;

    tx.schema()
        .create("page_view_countries", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("day").length(10);
            table.string("country").length(2);
            table.big_integer("views");
            table.big_integer("visitors");
            table.unique(["site_id", "day", "country"]);
        })
        .await?;

    // An empty string, not null, for a missing part, so the unique key holds.
    tx.schema()
        .create("page_view_campaigns", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("day").length(10);
            table.string("source").length(100);
            table.string("medium").length(100);
            table.string("campaign").length(100);
            table.big_integer("views");
            table.big_integer("visitors");
            table.unique(["site_id", "day", "source", "medium", "campaign"]);
        })
        .await?;

    tx.schema()
        .create("analytics_goals", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("name").length(100);
            table.string("kind").length(10);
            table.string("target").length(255);
            table.timestamps();
            table.unique(["site_id", "kind", "target"]);
        })
        .await?;

    tx.schema()
        .create("analytics_goal_hits", |table| {
            table.id();
            table.foreign_id("goal_id").references("analytics_goals").cascade_on_delete();
            table.string("day").length(10).index();
            table.string("visitor").length(16);
            table.timestamp("created_at");
        })
        .await?;

    tx.schema()
        .create("analytics_goal_totals", |table| {
            table.id();
            table.foreign_id("goal_id").references("analytics_goals").cascade_on_delete();
            table.string("day").length(10);
            table.big_integer("conversions");
            table.big_integer("visitors");
            table.unique(["goal_id", "day"]);
        })
        .await?;

    tx.schema()
        .create("web_vitals", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("day").length(10).index();
            table.string("path").length(255);
            table.string("metric").length(3);
            table.double("value");
            table.timestamp("created_at");
        })
        .await?;

    tx.schema()
        .create("web_vital_totals", |table| {
            table.id();
            table.big_integer("site_id");
            table.string("day").length(10);
            table.string("path").length(255);
            table.string("metric").length(3);
            table.double("p75");
            table.big_integer("samples");
            table.unique(["site_id", "day", "path", "metric"]);
        })
        .await
}
