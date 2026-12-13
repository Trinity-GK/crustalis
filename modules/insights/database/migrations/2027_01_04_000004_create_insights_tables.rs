use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Requests, queries and jobs are counted in five-minute buckets (`bucket` is the bucket's start,
    // in Unix seconds), so a busy site adds rows per route and bucket, not per request.
    tx.schema()
        .create("insight_requests", |table| {
            table.id();
            table.big_integer("bucket");
            table.string("method").length(10);
            table.string("route").length(255);
            table.big_integer("count").default(0);
            table.big_integer("failed").default(0);
            table.big_integer("slow").default(0);
            table.big_integer("total_ms").default(0);
            table.big_integer("max_ms").default(0);
            table.unique(["bucket", "method", "route"]);
        })
        .await?;

    tx.schema()
        .create("insight_queries", |table| {
            table.id();
            table.big_integer("bucket");
            table.string("fingerprint").length(16);
            table.text("sql");
            table.string("location").length(255);
            table.big_integer("count").default(0);
            table.big_integer("total_ms").default(0);
            table.big_integer("max_ms").default(0);
            table.unique(["bucket", "fingerprint"]);
        })
        .await?;

    tx.schema()
        .create("insight_jobs", |table| {
            table.id();
            table.big_integer("bucket");
            table.string("job").length(255);
            table.string("queue").length(100);
            table.big_integer("processed").default(0);
            table.big_integer("failed").default(0);
            table.big_integer("total_ms").default(0);
            table.big_integer("max_ms").default(0);
            table.unique(["bucket", "job", "queue"]);
        })
        .await?;

    // One row per scheduled task: its latest run and running totals.
    tx.schema()
        .create("insight_tasks", |table| {
            table.id();
            table.string("task").length(255).unique();
            table.big_integer("runs").default(0);
            table.big_integer("failures").default(0);
            table.string("last_status").length(16);
            table.big_integer("last_duration_ms").default(0);
            table.text("last_error").nullable();
            table.timestamp("last_run_at").nullable();
            table.timestamps();
        })
        .await?;

    // One row per kind of error (its type and where it was created); created_at is when it was
    // first seen, updated_at when it was last seen.
    tx.schema()
        .create("insight_errors", |table| {
            table.id();
            table.string("fingerprint").length(16).unique();
            table.string("kind").length(255);
            table.text("message");
            table.string("location").length(255);
            table.big_integer("count").default(0);
            table.timestamps();
            table.index(["updated_at"]);
        })
        .await
}
