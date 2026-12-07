use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};
use laravel::time::ToSpan;

/// The default connection reads `DATABASE_URL`, `DB_MAX_CONNECTIONS` (pool size per instance),
/// `DB_READ_HOSTS`/`DB_WRITE_URL`/`DB_STICKY` (read replicas) from the environment. On top of
/// those, the pool's timeouts can be tuned for the platform, in seconds:
///
/// - `DB_ACQUIRE_TIMEOUT`: how long a query waits for a free connection (default 30)
/// - `DB_IDLE_TIMEOUT`: closes connections idle this long, handing them back to the server or a
///   pooler like PgBouncer (default: never)
/// - `DB_MAX_LIFETIME`: recycles connections this old, so failovers and DNS changes are picked up
///   (default: never)
///
/// Size the pool so instances × `DB_MAX_CONNECTIONS` stays below the database's connection limit,
/// or put PgBouncer in front of it (see `compose.yaml`'s `pgbouncer` profile).
#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);

    database
        .add_connection(
            "postgres",
            ConnectionConfig::new("postgres://postgres@127.0.0.1/laravel"),
        )
        .apply_env(env);

    let default = database.default.clone();
    if let Some(mut connection) = database.connections.remove(&default) {
        if let Some(seconds) = env.get::<i64>("DB_ACQUIRE_TIMEOUT").filter(|seconds| *seconds > 0) {
            connection = connection.acquire_timeout(seconds.seconds());
        }
        if let Some(seconds) = env.get::<i64>("DB_IDLE_TIMEOUT").filter(|seconds| *seconds > 0) {
            connection = connection.idle_timeout(seconds.seconds());
        }
        if let Some(seconds) = env.get::<i64>("DB_MAX_LIFETIME").filter(|seconds| *seconds > 0) {
            connection = connection.max_lifetime(seconds.seconds());
        }
        database.connections.insert(default, connection);
    }

    database
}
