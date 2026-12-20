//! The `database`, `redis` and `memory` session drivers, changed so that overlapping requests on one
//! session don't erase each other's changes.
//!
//! The framework saves a request's whole session when it finishes, so of two requests that overlap,
//! the one finishing last writes back the snapshot it read and drops whatever the other stored. In
//! the admin that lost toasts, form errors and the return address after `/confirm-password` whenever
//! Save landed together with the editor's checks, blur validation or the notification summary (#135).
//! These stores remember the session each request read, and when it saves, apply only the keys it
//! changed to the session as it's stored by then.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use laravel::container::Registrar;
use laravel::context::Context;
use laravel::db::{self, Builder, DatabaseManager, Value, col, values};
use laravel::redis::client::{ExistenceCheck, SetExpiry, SetOptions};
use laravel::redis::{Commands, RedisManager};
use laravel::session::{Identity, MemoryStore, SessionStore, Write};
use laravel::time::Timestamp;
use serde_json::Map;

type Attributes = Map<String, serde_json::Value>;

/// Replaces the framework's `database`, `redis` and `memory` drivers with merging ones.
pub fn register(app: &mut Registrar) {
    app.sessions()
        .extend("database", |app| async move {
            let config = &app.config().session;
            let store = DatabaseStore {
                database: app.resolve::<DatabaseManager>().await?,
                connection: config.connection.clone(),
                table: config.table.clone(),
            };
            Ok(Merging::new(store, config.encrypt))
        })
        .extend("redis", |app| async move {
            let config = app.config();
            let store = RedisStore {
                redis: app.resolve::<RedisManager>().await?,
                connection: config.session.connection.clone(),
                prefix: config.cache.prefix.clone(),
            };
            Ok(Merging::new(store, config.session.encrypt))
        })
        .extend("memory", |app| async move {
            Ok(Merging::new(MemoryStore::default(), app.config().session.encrypt))
        });
}

/// Applies to `stored` the changes that `saved` made to `read`: keys `saved` added, changed or
/// removed. Objects merge key by key, so a request that changed one flashed value keeps another
/// request's. Where both changed a key, `saved` wins.
pub fn merge(stored: &mut Attributes, read: &Attributes, saved: &Attributes) {
    for key in read.keys().chain(saved.keys()) {
        let (before, after) = (read.get(key), saved.get(key));
        if before == after {
            continue;
        }
        match (before, after, stored.get_mut(key)) {
            (
                Some(serde_json::Value::Object(before)),
                Some(serde_json::Value::Object(after)),
                Some(serde_json::Value::Object(now)),
            ) => merge(now, before, after),
            (_, Some(after), _) => {
                stored.insert(key.clone(), after.clone());
            }
            (_, None, _) => {
                stored.remove(key);
            }
        }
    }
}

/// How long a read waits for its request's save before it's dropped, such as when the request failed.
const UNSAVED: Duration = Duration::from_secs(600);

/// The hidden context value that names a request's read in [`Merging::reads`].
const READ_KEY: &str = "session.read";

struct Merging<S> {
    inner: S,
    encrypted: bool,
    reads: Mutex<HashMap<u64, Read>>,
    next_read: AtomicU64,
}

/// The session a request read, by ID.
struct Read {
    id: String,
    attributes: Attributes,
    at: Instant,
}

impl<S> Merging<S> {
    fn new(inner: S, encrypted: bool) -> Self {
        Self {
            inner,
            encrypted,
            reads: Mutex::default(),
            next_read: AtomicU64::new(0),
        }
    }

    fn decode(&self, payload: &str) -> Option<Attributes> {
        let json = match self.encrypted {
            true => laravel::crypt::decrypt_string(payload).ok()?,
            false => payload.to_owned(),
        };
        serde_json::from_str(&json).ok()
    }

    fn encode(&self, attributes: &Attributes) -> laravel::Result<String> {
        let json = serde_json::to_string(attributes)?;
        match self.encrypted {
            true => laravel::crypt::encrypt_string(&json),
            false => Ok(json),
        }
    }

    fn reads(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Read>> {
        self.reads.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn remember_read(&self, id: &str, attributes: Attributes) {
        if Context::current().is_none() {
            return;
        }
        let key = self.next_read.fetch_add(1, Ordering::Relaxed);
        let mut reads = self.reads();
        reads.retain(|_, read| read.at.elapsed() < UNSAVED);
        reads.insert(
            key,
            Read {
                id: id.to_owned(),
                attributes,
                at: Instant::now(),
            },
        );
        laravel::context::add_hidden(READ_KEY, key);
    }

    /// The session this request read as `id`, taken so a second save of it starts afresh.
    fn take_read(&self, id: &str) -> Option<Attributes> {
        Context::current()?;
        let key = laravel::context::get_hidden::<u64>(READ_KEY)?;
        laravel::context::forget_hidden(READ_KEY);
        self.reads()
            .remove(&key)
            .filter(|read| read.id == id)
            .map(|read| read.attributes)
    }
}

impl<S: SessionStore> SessionStore for Merging<S> {
    async fn read(&self, id: &str, lifetime: Duration) -> laravel::Result<Option<String>> {
        let payload = self.inner.read(id, lifetime).await?;
        if let Some(attributes) = payload.as_deref().and_then(|payload| self.decode(payload)) {
            self.remember_read(id, attributes);
        }
        Ok(payload)
    }

    async fn write(
        &self,
        id: &str,
        payload: String,
        lifetime: Duration,
        identity: &Identity,
        write: Write,
    ) -> laravel::Result<()> {
        let read = match write {
            Write::Existing => self.take_read(id),
            Write::New => None,
        };
        let (Some(read), Some(saved)) = (read, self.decode(&payload)) else {
            return self.inner.write(id, payload, lifetime, identity, write).await;
        };
        // Gone since the request read it, such as signed out in another tab: keep it gone.
        let Some(stored) = self.inner.read(id, lifetime).await? else {
            return Ok(());
        };
        let Some(mut attributes) = self.decode(&stored) else {
            return self.inner.write(id, payload, lifetime, identity, write).await;
        };

        merge(&mut attributes, &read, &saved);
        let payload = match attributes == saved {
            true => payload,
            false => self.encode(&attributes)?,
        };
        self.inner.write(id, payload, lifetime, identity, write).await
    }

    async fn destroy(&self, id: &str) -> laravel::Result<()> {
        self.inner.destroy(id).await
    }

    async fn destroy_others(&self, user_id: &serde_json::Value, except: &str) -> laravel::Result<()> {
        self.inner.destroy_others(user_id, except).await
    }

    async fn collect_garbage(&self, lifetime: Duration) -> laravel::Result<()> {
        self.inner.collect_garbage(lifetime).await
    }
}

/// The framework's `database` session store, which isn't public.
struct DatabaseStore {
    database: Arc<DatabaseManager>,
    connection: Option<String>,
    table: String,
}

impl DatabaseStore {
    fn sessions(&self) -> laravel::Result<Builder> {
        let connection = match &self.connection {
            Some(name) => self.database.connection(name)?,
            None => self.database.default_connection()?,
        };
        Ok(connection.table(self.table.as_str()))
    }
}

impl SessionStore for DatabaseStore {
    async fn read(&self, id: &str, lifetime: Duration) -> laravel::Result<Option<String>> {
        // A replica may not have the previous request's write yet.
        self.sessions()?
            .select(["payload"])
            .filter(col("id").eq(id) & col("last_activity").ge(idle_since(lifetime)))
            .use_write_connection()
            .into_query()
            .retry_on_lost_connection()
            .scalar()
            .await
    }

    async fn write(
        &self,
        id: &str,
        payload: String,
        _lifetime: Duration,
        identity: &Identity,
        write: Write,
    ) -> laravel::Result<()> {
        let sessions = self.sessions()?;
        // A guest's ID is a literal NULL, which fits whatever type the column has.
        let row = values! {
            user_id: identity.user_id().map(|user_id| db::expr(bindable(user_id))),
            ip_address: identity.ip_address().map(|ip| ip.to_string()),
            user_agent: identity.user_agent(),
            payload: payload,
            last_activity: laravel::now().timestamp(),
        };

        // Only update a session that was read, so a request in flight during a logout can't store it again.
        match write {
            Write::Existing => sessions.filter(col("id").eq(id)).update(row).await?,
            Write::New => {
                let updates = ["user_id", "ip_address", "user_agent", "payload", "last_activity"];
                sessions.upsert(row.set("id", id), ["id"], updates).await?
            }
        };
        Ok(())
    }

    async fn destroy_others(&self, user_id: &serde_json::Value, except: &str) -> laravel::Result<()> {
        self.sessions()?
            .filter(col("user_id").eq(bindable(user_id)) & col("id").ne(except))
            .delete()
            .await?;
        Ok(())
    }

    async fn destroy(&self, id: &str) -> laravel::Result<()> {
        self.sessions()?.filter(col("id").eq(id)).delete().await?;
        Ok(())
    }

    async fn collect_garbage(&self, lifetime: Duration) -> laravel::Result<()> {
        self.sessions()?
            .filter(col("last_activity").lt(idle_since(lifetime)))
            .delete()
            .await?;
        Ok(())
    }
}

fn idle_since(lifetime: Duration) -> Timestamp {
    laravel::now()
        .timestamp()
        .checked_sub(lifetime)
        .unwrap_or(Timestamp::MIN)
}

/// A user's ID bound as the `BIGINT` that `sessions.user_id` is.
fn bindable(user_id: &serde_json::Value) -> Value<'_> {
    match user_id {
        serde_json::Value::Number(id) if id.is_i64() => Value::BigInteger(id.as_i64()),
        serde_json::Value::Number(id) if id.is_u64() => Value::UnsignedInteger(id.as_u64()),
        other => Value::Text(Some(other.to_string().into())),
    }
}

/// The framework's `redis` session store, which isn't public.
struct RedisStore {
    redis: Arc<RedisManager>,
    connection: Option<String>,
    prefix: String,
}

impl RedisStore {
    fn connection(&self) -> laravel::Result<laravel::redis::Connection> {
        match &self.connection {
            Some(name) => self.redis.connection(name),
            None => self.redis.default_connection(),
        }
    }

    fn key(&self, id: &str) -> String {
        format!("{}{id}", self.prefix)
    }
}

impl SessionStore for RedisStore {
    async fn read(&self, id: &str, _lifetime: Duration) -> laravel::Result<Option<String>> {
        Ok(self.connection()?.get(self.key(id)).await?)
    }

    async fn write(
        &self,
        id: &str,
        payload: String,
        lifetime: Duration,
        _identity: &Identity,
        write: Write,
    ) -> laravel::Result<()> {
        let milliseconds = u64::try_from(lifetime.as_millis()).unwrap_or(u64::MAX);
        let mut options = SetOptions::default().with_expiration(SetExpiry::PX(milliseconds));
        // Only rewrite a session that's still stored, so a request in flight during a logout can't store it again.
        if write == Write::Existing {
            options = options.conditional_set(ExistenceCheck::XX);
        }
        self.connection()?.set_options(self.key(id), payload, options).await?;
        Ok(())
    }

    async fn destroy(&self, id: &str) -> laravel::Result<()> {
        self.connection()?.del(self.key(id)).await?;
        Ok(())
    }
}
